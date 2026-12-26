package dev.harshp.flashtruth

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.SurfaceTexture
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.mutableStateOf
import dev.harshp.flashtruth.ui.FlashTruthTheme
import dev.harshp.flashtruth.ui.TruthScreen
import dev.harshp.flashtruth.ui.UiState
import java.io.File

/**
 * The only screen. It keeps the display on, keeps the camera open while it is visible, and runs
 * the laptop's commands (intents from `adb shell am start`, see [Commands]).
 */
class MainActivity : ComponentActivity() {
    private val ui = mutableStateOf(UiState())
    private var recorder: Recorder? = null
    private var texture: SurfaceTexture? = null

    private val runsDir: File by lazy { File(getExternalFilesDir(null), "runs").apply { mkdirs() } }

    private val askCamera = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        ui.value = ui.value.copy(hasPermission = granted, note = if (granted) null else "The camera is needed to film runs.")
        if (granted) openIfReady()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val granted = checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED
        ui.value = ui.value.copy(hasPermission = granted, recent = RunLog.recent(runsDir))
        if (granted) {
            val cams = CameraProbe.read(this)
            ui.value = ui.value.copy(mode = ModePlanner.choose(cams))
            writeProbe(cams)
        }
        setContent {
            FlashTruthTheme {
                TruthScreen(
                    state = ui.value,
                    onTexture = { t ->
                        texture = t
                        openIfReady()
                    },
                    onTestClip = { handle(Parsed.Ok(Command.Record("test-${System.currentTimeMillis()}", 2000))) },
                    onProbe = { handle(Parsed.Ok(Command.Probe)) },
                    onGrant = { askCamera.launch(Manifest.permission.CAMERA) },
                )
            }
        }
        handle(parse(intent))
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(parse(intent))
    }

    override fun onStart() {
        super.onStart()
        openIfReady()
    }

    override fun onStop() {
        recorder?.close()
        super.onStop()
    }

    override fun onDestroy() {
        recorder?.shutdown()
        recorder = null
        super.onDestroy()
    }

    private fun parse(i: Intent?): Parsed {
        val duration = if (i?.hasExtra("duration_ms") == true) i.getLongExtra("duration_ms", -1) else null
        return Commands.parse(i?.action, i?.getStringExtra("run_id"), duration)
    }

    private fun setCamera(c: CameraState) = runOnUiThread {
        ui.value = ui.value.copy(camera = c, recent = RunLog.recent(runsDir))
    }

    private fun openIfReady() {
        val t = texture ?: return
        val mode = ui.value.mode ?: return
        if (!ui.value.hasPermission) return
        val r = recorder ?: Recorder(this, runsDir, ::setCamera).also { recorder = it }
        r.open(mode, t)
    }

    private fun handle(p: Parsed) {
        when (p) {
            Parsed.NotACommand -> {}
            is Parsed.Bad -> {
                p.runId?.let { StatusFile(runsDir, it).write(StatusLines.error(p.reason)) }
                ui.value = ui.value.copy(note = p.reason)
            }
            is Parsed.Ok -> when (val c = p.command) {
                Command.Probe -> {
                    if (ui.value.hasPermission) writeProbe(CameraProbe.read(this))
                    ui.value = ui.value.copy(note = "probe.json written")
                }
                is Command.Record -> {
                    if (!ui.value.hasPermission || ui.value.mode == null) {
                        StatusFile(runsDir, c.runId).write(StatusLines.error("no camera permission or no usable mode"))
                    } else {
                        // A cold start from `am start` gets here before the preview exists: the
                        // recorder queues the run until its session is ready.
                        val r = recorder ?: Recorder(this, runsDir, ::setCamera).also { recorder = it }
                        r.record(c)
                    }
                }
            }
        }
    }

    /** `files/probe.json` next to `files/runs/`; the laptop reads it with `adb shell cat`. */
    private fun writeProbe(cams: List<CameraCaps>) {
        val json = ProbeJson.build(Build.MODEL, Build.VERSION.SDK_INT, cams, ModePlanner.choose(cams))
        File(getExternalFilesDir(null), "probe.json").writeText(json)
    }
}
