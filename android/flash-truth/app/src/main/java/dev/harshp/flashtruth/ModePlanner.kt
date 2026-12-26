package dev.harshp.flashtruth

/** One high-speed configuration a camera declares: a size and a fixed or ranged fps. */
data class HighSpeedConfig(val width: Int, val height: Int, val fpsMin: Int, val fpsMax: Int)

/** What the app needs to know about one camera, read from CameraCharacteristics (CameraProbe.kt). */
data class CameraCaps(
    val id: String,
    val facingBack: Boolean,
    val hardwareLevel: String,
    /** Empty unless the camera has CONSTRAINED_HIGH_SPEED_VIDEO. */
    val highSpeed: List<HighSpeedConfig>,
    /** CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES as (min, max). */
    val aeFpsRanges: List<Pair<Int, Int>>,
    /** Sizes the MediaRecorder output can take in a normal session. */
    val recorderSizes: List<Pair<Int, Int>>,
)

/** The way the app films. */
data class CaptureMode(
    val cameraId: String,
    val width: Int,
    val height: Int,
    val fps: Int,
    /** A constrained high-speed session (plan A) rather than a normal one (the fallback). */
    val highSpeed: Boolean,
) {
    /**
     * Below 120 fps the phone takes fewer than 2 pictures per frame of a 60 Hz screen, so a flash
     * that lasts one screen frame can fall between two phone frames: the laptop marks such clips.
     */
    val lowConfidence: Boolean get() = fps < 120

    /** About 0.2 bits per pixel per frame, from 8 to 100 Mbit/s (720p at 240 fps: 44 Mbit/s). */
    val bitRate: Int get() = (width.toLong() * height * fps / 5).coerceIn(8_000_000, 100_000_000).toInt()

    fun describe(): String =
        "${width}×${height} · $fps fps · " + if (highSpeed) "high speed" else "normal session"
}

object ModePlanner {
    /** The short side the analysis needs to read the frame-code cells: 720 px. */
    const val MIN_SHORT_SIDE = 720

    /**
     * Picks how to film. Back cameras only when there is one. A fixed high-speed range
     * (fpsMin == fpsMax) with a short side of at least [MIN_SHORT_SIDE] wins: the highest fps, then
     * the largest size. Without one, a normal session at the largest recorder size up to 1920×1080
     * and the highest fixed AE range up to 60 fps (30 if there is none).
     */
    fun choose(cameras: List<CameraCaps>): CaptureMode? {
        val pool = cameras.filter { it.facingBack }.ifEmpty { cameras }
        val high = pool.flatMap { cam ->
            cam.highSpeed
                .filter { it.fpsMin == it.fpsMax && minOf(it.width, it.height) >= MIN_SHORT_SIDE }
                .map { CaptureMode(cam.id, it.width, it.height, it.fpsMax, highSpeed = true) }
        }
        high.maxWithOrNull(compareBy<CaptureMode>({ it.fps }, { it.width * it.height }))?.let { return it }

        val normal = pool.mapNotNull { cam ->
            val size = cam.recorderSizes
                .filter { (w, h) -> maxOf(w, h) <= 1920 && minOf(w, h) <= 1080 && minOf(w, h) >= MIN_SHORT_SIDE }
                .maxByOrNull { (w, h) -> w * h } ?: return@mapNotNull null
            val fps = cam.aeFpsRanges.filter { (lo, hi) -> lo == hi && hi <= 60 }.maxOfOrNull { it.second } ?: 30
            CaptureMode(cam.id, size.first, size.second, fps, highSpeed = false)
        }
        return normal.maxWithOrNull(compareBy<CaptureMode>({ it.fps }, { it.width * it.height }))
    }
}

/** `probe.json`: every camera's capabilities and the mode [ModePlanner] picked, for the laptop. */
object ProbeJson {
    private fun str(s: String) = "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"") + "\""

    fun build(model: String, sdk: Int, cameras: List<CameraCaps>, chosen: CaptureMode?): String {
        val cams = cameras.joinToString(",\n    ") { c ->
            val hs = c.highSpeed.joinToString(", ") { "[${it.width}, ${it.height}, ${it.fpsMin}, ${it.fpsMax}]" }
            val ae = c.aeFpsRanges.joinToString(", ") { "[${it.first}, ${it.second}]" }
            val rs = c.recorderSizes.joinToString(", ") { "[${it.first}, ${it.second}]" }
            "{\"id\": ${str(c.id)}, \"facing_back\": ${c.facingBack}, \"hardware_level\": ${str(c.hardwareLevel)}, " +
                "\"high_speed\": [$hs], \"ae_fps_ranges\": [$ae], \"recorder_sizes\": [$rs]}"
        }
        val mode = chosen?.let {
            "{\"camera_id\": ${str(it.cameraId)}, \"width\": ${it.width}, \"height\": ${it.height}, " +
                "\"fps\": ${it.fps}, \"high_speed\": ${it.highSpeed}, \"low_confidence\": ${it.lowConfidence}}"
        } ?: "null"
        return "{\n  \"model\": ${str(model)},\n  \"sdk\": $sdk,\n  \"chosen\": $mode,\n  \"cameras\": [\n    $cams\n  ]\n}\n"
    }
}
