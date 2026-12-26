package dev.harshp.flashtruth

import android.graphics.Bitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import dev.harshp.flashtruth.ui.FlashTruthTheme
import dev.harshp.flashtruth.ui.TruthScreen
import dev.harshp.flashtruth.ui.UiState
import java.io.File
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Renders the screen in each state on the JVM. The camera preview is not drawn (hasPermission is
 * false or the TextureView has no camera), so these tests check the panel: texts, the low-fps
 * warning and which buttons are enabled. With -Dflashtruth.shots=<dir> they also save PNGs.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "w891dp-h411dp-land")
class ScreenTest {
    @get:Rule val rule = createComposeRule()

    private val fast = CaptureMode("0", 1280, 720, 240, highSpeed = true)
    private val slow = CaptureMode("0", 1920, 1080, 60, highSpeed = false)

    private fun show(state: UiState) = rule.setContent {
        FlashTruthTheme { TruthScreen(state, onTexture = {}, onTestClip = {}, onProbe = {}, onGrant = {}, cameraView = false) }
    }

    private fun shot(name: String) {
        val dir = System.getProperty("flashtruth.shots") ?: return
        val bmp = rule.onRoot().captureToImage().asAndroidBitmap()
        File(dir).mkdirs()
        File(dir, "$name.png").outputStream().use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test fun readyHighSpeed() {
        show(UiState(hasPermission = true, camera = CameraState.Ready, mode = fast,
            recent = listOf(RunSummary("calc-001-1798243918519", "done", 9_437_184))))
        rule.onNodeWithText("1280×720 · 240 fps · high speed").assertExists()
        rule.onNodeWithText("Waiting for the laptop").assertExists()
        rule.onNodeWithText("Test clip").assertIsEnabled()
        rule.onNodeWithText("done · 9216 KB").assertExists()
        rule.onNodeWithText("Under 120 fps", substring = true).assertDoesNotExist()
        shot("ready-240fps")
    }

    @Test fun recordingDisablesTestClip() {
        show(UiState(hasPermission = true, mode = fast,
            camera = CameraState.Recording("edit-002-1798243920000", System.currentTimeMillis() - 1900, 3800)))
        rule.onNodeWithText("Recording edit-002-1798243920000").assertExists()
        rule.onNodeWithText("Test clip").assertIsNotEnabled()
        shot("recording")
    }

    @Test fun sixtyFpsWarnsAndFailureShowsTheReason() {
        show(UiState(hasPermission = true, mode = slow, camera = CameraState.Failed("camera error 4")))
        rule.onNodeWithText("Under 120 fps", substring = true).assertExists()
        rule.onNodeWithText("camera error 4").assertExists()
        shot("failed-60fps")
    }

    @Test
    @Config(qualifiers = "w891dp-h411dp-land-night")
    fun darkThemeReady() {
        show(UiState(hasPermission = true, camera = CameraState.Ready, mode = fast))
        rule.onNodeWithText("Waiting for the laptop").assertExists()
        shot("ready-240fps-dark")
    }

    @Test fun noPermissionOffersTheGrant() {
        show(UiState(hasPermission = false))
        rule.onNodeWithText("Allow the camera").assertIsEnabled()
        rule.onNodeWithText("No runs yet").assertExists()
        shot("no-permission")
    }
}
