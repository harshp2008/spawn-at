package dev.harshp.flashtruth

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraConstrainedHighSpeedCaptureSession
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CaptureRequest
import android.hardware.camera2.params.OutputConfiguration
import android.hardware.camera2.params.SessionConfiguration
import android.media.MediaCodec
import android.media.MediaRecorder
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.util.Range
import android.view.Surface
import java.io.File
import java.util.concurrent.Executor

/** What the screen shows about the camera. */
sealed interface CameraState {
    data object Closed : CameraState
    data object Opening : CameraState
    data object Ready : CameraState
    data class Recording(val runId: String, val startedMs: Long, val durationMs: Long) : CameraState
    data class Failed(val message: String) : CameraState
}

/**
 * Films clips with Camera2. The session is opened once with two outputs, the preview and a
 * persistent recorder surface, so a run only has to prepare a new MediaRecorder (no session
 * rebuild). While a clip records, auto exposure and white balance are locked, so that the
 * brightness of the screen in the clip changes only when the screen changes.
 *
 * All camera calls run on one background thread; [onState] is called on that thread.
 */
class Recorder(
    private val context: Context,
    private val runsDir: File,
    private val onState: (CameraState) -> Unit,
) {
    private val thread = HandlerThread("flash-truth-camera").apply { start() }
    private val handler = Handler(thread.looper)
    private val executor = Executor { handler.post(it) }
    private val persistent: Surface = MediaCodec.createPersistentInputSurface()
    private var device: CameraDevice? = null
    private var session: CameraCaptureSession? = null
    private var preview: Surface? = null
    private var mode: CaptureMode? = null
    private var recorder: MediaRecorder? = null
    private var current: Command.Record? = null
    private var pending: Command.Record? = null
    private var ready = false

    private fun log(msg: String) = Log.i("FlashTruth", msg)

    /** Opens [m]'s camera with [texture] as the preview. Call again after [close]. */
    @SuppressLint("MissingPermission") // MainActivity calls this only after CAMERA is granted.
    fun open(m: CaptureMode, texture: SurfaceTexture) = handler.post {
        if (device != null) return@post
        mode = m
        onState(CameraState.Opening)
        texture.setDefaultBufferSize(m.width, m.height)
        preview = Surface(texture)
        // A persistent surface gets its buffer size only from a prepared recorder: prepare one
        // into a scratch file and throw it away, as the camera samples do.
        val scratch = File(context.cacheDir, "prepare.mp4")
        try {
            newRecorder(m, scratch).release()
        } catch (e: Exception) {
            fail("cannot prepare the recorder: ${e.message}")
            return@post
        }
        scratch.delete()
        val manager = context.getSystemService(CameraManager::class.java)
        try {
            manager.openCamera(m.cameraId, executor, object : CameraDevice.StateCallback() {
                override fun onOpened(camera: CameraDevice) {
                    device = camera
                    createSession(camera, m)
                }

                override fun onDisconnected(camera: CameraDevice) {
                    camera.close()
                    device = null
                    fail("camera disconnected (another app took it?)")
                }

                override fun onError(camera: CameraDevice, error: Int) {
                    camera.close()
                    device = null
                    fail("camera error $error")
                }
            })
        } catch (e: Exception) {
            fail("cannot open camera ${m.cameraId}: ${e.message}")
        }
    }

    private fun newRecorder(m: CaptureMode, file: File): MediaRecorder = MediaRecorder(context).apply {
        setVideoSource(MediaRecorder.VideoSource.SURFACE)
        setOutputFormat(MediaRecorder.OutputFormat.MPEG_4)
        setOutputFile(file.absolutePath)
        setVideoEncodingBitRate(m.bitRate)
        // The container rate is the capture rate, so every captured frame is kept and the clip
        // plays fast; the laptop counts frames, not seconds.
        setVideoFrameRate(m.fps)
        setVideoSize(m.width, m.height)
        setVideoEncoder(MediaRecorder.VideoEncoder.H264)
        setInputSurface(persistent)
        prepare()
    }

    private fun createSession(camera: CameraDevice, m: CaptureMode) {
        val outputs = listOfNotNull(preview, persistent).map { OutputConfiguration(it) }
        val type = if (m.highSpeed) SessionConfiguration.SESSION_HIGH_SPEED else SessionConfiguration.SESSION_REGULAR
        val config = SessionConfiguration(type, outputs, executor, object : CameraCaptureSession.StateCallback() {
            override fun onConfigured(s: CameraCaptureSession) {
                session = s
                repeat(recording = false)
                ready = true
                onState(CameraState.Ready)
                pending?.let { pending = null; startRecord(it) }
            }

            override fun onConfigureFailed(s: CameraCaptureSession) =
                fail("the camera refused ${m.describe()}")
        })
        try {
            camera.createCaptureSession(config)
        } catch (e: Exception) {
            fail("cannot create the session: ${e.message}")
        }
    }

    /** The repeating request: preview only, or preview and recorder with exposure locked. */
    private fun repeat(recording: Boolean) {
        val s = session ?: return
        val cam = device ?: return
        val m = mode ?: return
        val b = cam.createCaptureRequest(CameraDevice.TEMPLATE_RECORD)
        preview?.let { b.addTarget(it) }
        if (recording) b.addTarget(persistent)
        b.set(CaptureRequest.CONTROL_AE_TARGET_FPS_RANGE, Range(m.fps, m.fps))
        b.set(CaptureRequest.CONTROL_AE_LOCK, recording)
        b.set(CaptureRequest.CONTROL_AWB_LOCK, recording)
        b.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_VIDEO)
        if (s is CameraConstrainedHighSpeedCaptureSession) {
            s.setRepeatingBurst(s.createHighSpeedRequestList(b.build()), null, handler)
        } else {
            s.setRepeatingRequest(b.build(), null, handler)
        }
    }

    /** Films [cmd]; queued until the session is ready if the camera is still opening. */
    fun record(cmd: Command.Record) = handler.post {
        when {
            current != null -> StatusFile(runsDir, cmd.runId).write(StatusLines.error("busy with ${current?.runId}"))
            !ready -> pending = cmd
            else -> startRecord(cmd)
        }
    }

    private fun startRecord(cmd: Command.Record) {
        val m = mode ?: return
        val status = StatusFile(runsDir, cmd.runId)
        runsDir.mkdirs()
        val file = File(runsDir, "${cmd.runId}.mp4")
        try {
            val r = newRecorder(m, file)
            repeat(recording = true)
            r.start()
            recorder = r
            current = cmd
            val now = System.currentTimeMillis()
            status.write(StatusLines.recording(now))
            log("recording ${cmd.runId} for ${cmd.durationMs} ms, ${m.describe()}")
            onState(CameraState.Recording(cmd.runId, now, cmd.durationMs))
            handler.postDelayed({ stopRecord() }, cmd.durationMs)
        } catch (e: Exception) {
            status.write(StatusLines.error("cannot start: ${e.message}"))
            recorder?.release()
            recorder = null
            repeat(recording = false)
        }
    }

    private fun stopRecord() {
        val cmd = current ?: return
        val status = StatusFile(runsDir, cmd.runId)
        val file = File(runsDir, "${cmd.runId}.mp4")
        try {
            recorder?.stop()
            status.write(StatusLines.done(file.length()))
        } catch (e: RuntimeException) {
            // MediaRecorder.stop throws when no frame reached the encoder.
            status.write(StatusLines.error("stop failed, no frames? ${e.message}"))
        } finally {
            recorder?.release()
            recorder = null
            current = null
            repeat(recording = false)
            onState(CameraState.Ready)
        }
    }

    private fun fail(msg: String) {
        log(msg)
        ready = false
        pending?.let { StatusFile(runsDir, it.runId).write(StatusLines.error(msg)) }
        pending = null
        onState(CameraState.Failed(msg))
    }

    /** Stops a clip in progress (it is written as an error) and closes the camera. */
    fun close() = handler.post {
        current?.let { StatusFile(runsDir, it.runId).write(StatusLines.error("app closed while recording")) }
        recorder?.release()
        recorder = null
        current = null
        ready = false
        session?.close()
        session = null
        device?.close()
        device = null
        preview?.release()
        preview = null
        onState(CameraState.Closed)
    }

    fun shutdown() {
        close()
        handler.post { persistent.release() }
        thread.quitSafely()
    }
}
