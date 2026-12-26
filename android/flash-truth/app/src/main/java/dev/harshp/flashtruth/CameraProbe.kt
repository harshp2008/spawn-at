package dev.harshp.flashtruth

import android.content.Context
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.media.MediaRecorder

/** Reads every camera's video capabilities. Read-only: it opens no camera and changes nothing. */
object CameraProbe {
    private fun level(v: Int?): String = when (v) {
        CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_LEGACY -> "LEGACY"
        CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_LIMITED -> "LIMITED"
        CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_FULL -> "FULL"
        CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_3 -> "LEVEL_3"
        CameraMetadata.INFO_SUPPORTED_HARDWARE_LEVEL_EXTERNAL -> "EXTERNAL"
        else -> "UNKNOWN($v)"
    }

    fun read(context: Context): List<CameraCaps> {
        val manager = context.getSystemService(CameraManager::class.java)
        return manager.cameraIdList.map { id ->
            val ch = manager.getCameraCharacteristics(id)
            val caps = ch.get(CameraCharacteristics.REQUEST_AVAILABLE_CAPABILITIES)?.toList() ?: emptyList()
            val map = ch.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
            val highSpeed = if (map != null &&
                caps.contains(CameraMetadata.REQUEST_AVAILABLE_CAPABILITIES_CONSTRAINED_HIGH_SPEED_VIDEO)
            ) {
                map.highSpeedVideoSizes.flatMap { size ->
                    map.getHighSpeedVideoFpsRangesFor(size).map { r ->
                        HighSpeedConfig(size.width, size.height, r.lower, r.upper)
                    }
                }
            } else {
                emptyList()
            }
            CameraCaps(
                id = id,
                facingBack = ch.get(CameraCharacteristics.LENS_FACING) == CameraMetadata.LENS_FACING_BACK,
                hardwareLevel = level(ch.get(CameraCharacteristics.INFO_SUPPORTED_HARDWARE_LEVEL)),
                highSpeed = highSpeed,
                aeFpsRanges = ch.get(CameraCharacteristics.CONTROL_AE_AVAILABLE_TARGET_FPS_RANGES)
                    ?.map { it.lower to it.upper } ?: emptyList(),
                recorderSizes = map?.getOutputSizes(MediaRecorder::class.java)
                    ?.map { it.width to it.height } ?: emptyList(),
            )
        }
    }
}
