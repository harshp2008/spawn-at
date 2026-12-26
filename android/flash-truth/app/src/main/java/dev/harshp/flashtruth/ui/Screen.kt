package dev.harshp.flashtruth.ui

import android.graphics.SurfaceTexture
import android.view.TextureView
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import dev.harshp.flashtruth.CameraState
import dev.harshp.flashtruth.CaptureMode
import dev.harshp.flashtruth.RunSummary
import kotlinx.coroutines.delay

/** Everything the screen shows. */
data class UiState(
    val hasPermission: Boolean = false,
    val camera: CameraState = CameraState.Closed,
    val mode: CaptureMode? = null,
    val recent: List<RunSummary> = emptyList(),
    val note: String? = null,
)

/**
 * Landscape: the camera preview with a framing guide on the left (the phone films the laptop
 * screen), a 360 dp panel on the right with the state, two actions and the last runs.
 */
@Composable
fun TruthScreen(
    state: UiState,
    onTexture: (SurfaceTexture) -> Unit,
    onTestClip: () -> Unit,
    onProbe: () -> Unit,
    onGrant: () -> Unit,
    // False only in the JVM screen tests: Robolectric cannot draw a TextureView.
    cameraView: Boolean = true,
) {
    Surface(color = MaterialTheme.colorScheme.background, modifier = Modifier.fillMaxSize()) {
        BoxWithConstraints(modifier = Modifier.fillMaxSize().safeDrawingPadding().padding(16.dp)) {
            if (maxWidth >= maxHeight) {
                Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Box(Modifier.weight(1f).fillMaxHeight(), contentAlignment = Alignment.Center) {
                        Preview(state, onTexture, cameraView)
                    }
                    Panel(state, onTestClip, onProbe, onGrant, Modifier.width(360.dp).fillMaxHeight())
                }
            } else {
                // Android 16 ignores the landscape lock on large screens; stack the panel then.
                Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { Preview(state, onTexture, cameraView) }
                    Panel(state, onTestClip, onProbe, onGrant, Modifier.fillMaxWidth().weight(1f))
                }
            }
        }
    }
}

@Composable
private fun Preview(state: UiState, onTexture: (SurfaceTexture) -> Unit, cameraView: Boolean) {
    val ratio = state.mode?.let { it.width.toFloat() / it.height } ?: (16f / 9f)
    Box(
        modifier = Modifier
            .aspectRatio(ratio)
            .clip(MaterialTheme.shapes.extraLarge)
            .semantics { contentDescription = "Camera preview" },
    ) {
        if (state.hasPermission && cameraView) {
            AndroidView(
                modifier = Modifier.fillMaxSize(),
                factory = { ctx ->
                    TextureView(ctx).apply {
                        surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                            override fun onSurfaceTextureAvailable(t: SurfaceTexture, w: Int, h: Int) = onTexture(t)
                            override fun onSurfaceTextureSizeChanged(t: SurfaceTexture, w: Int, h: Int) {}
                            override fun onSurfaceTextureDestroyed(t: SurfaceTexture) = true
                            override fun onSurfaceTextureUpdated(t: SurfaceTexture) {}
                        }
                    }
                },
            )
        } else {
            Surface(color = MaterialTheme.colorScheme.surfaceContainerHighest, modifier = Modifier.fillMaxSize()) {}
        }
        FramingGuide(MaterialTheme.colorScheme.primary)
    }
}

/** Four corner brackets 6% in from the edges: the four white corner squares go inside them. */
@Composable
private fun FramingGuide(color: Color) {
    Canvas(modifier = Modifier.fillMaxSize()) {
        val inset = size.minDimension * 0.06f
        val arm = size.minDimension * 0.12f
        val stroke = 4.dp.toPx()
        val corners = listOf(
            Offset(inset, inset) to Offset(1f, 1f),
            Offset(size.width - inset, inset) to Offset(-1f, 1f),
            Offset(size.width - inset, size.height - inset) to Offset(-1f, -1f),
            Offset(inset, size.height - inset) to Offset(1f, -1f),
        )
        for ((p, d) in corners) {
            drawLine(color, p, Offset(p.x + d.x * arm, p.y), stroke, StrokeCap.Round)
            drawLine(color, p, Offset(p.x, p.y + d.y * arm), stroke, StrokeCap.Round)
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun Panel(
    state: UiState,
    onTestClip: () -> Unit,
    onProbe: () -> Unit,
    onGrant: () -> Unit,
    modifier: Modifier,
) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Text("Flash truth", style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.onBackground)
        StatusCard(state)
        if (!state.hasPermission) {
            Button(onClick = onGrant, shapes = ButtonDefaults.shapes(), modifier = Modifier.fillMaxWidth()) {
                Text("Allow the camera")
            }
        } else {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                val idle = state.camera is CameraState.Ready
                Button(onClick = onTestClip, enabled = idle, shapes = ButtonDefaults.shapes(), modifier = Modifier.weight(1f)) {
                    Text("Test clip")
                }
                OutlinedButton(onClick = onProbe, shapes = ButtonDefaults.shapes(), modifier = Modifier.weight(1f)) {
                    Text("Probe")
                }
            }
        }
        Text("Last runs", style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        LazyColumn(modifier = Modifier.weight(1f).fillMaxWidth().clip(MaterialTheme.shapes.large)) {
            if (state.recent.isEmpty()) {
                item {
                    ListItem(
                        supportingContent = { Text("The laptop starts each run with adb.") },
                        colors = ListItemDefaults.colors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
                    ) { Text("No runs yet") }
                }
            }
            items(state.recent, key = { it.runId }) { run ->
                ListItem(
                    supportingContent = {
                        Text(run.bytes?.let { "${run.state} · ${it / 1024} KB" } ?: run.state)
                    },
                    colors = ListItemDefaults.colors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
                ) { Text(run.runId, style = MaterialTheme.typography.bodyMedium) }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun StatusCard(state: UiState) {
    val scheme = MaterialTheme.colorScheme
    Surface(
        color = scheme.surfaceContainerHigh,
        shape = MaterialTheme.shapes.large,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val mode = state.mode
            Text(
                mode?.describe() ?: "No usable camera mode",
                style = MaterialTheme.typography.titleMedium,
                color = scheme.onSurface,
            )
            if (mode != null && mode.lowConfidence) {
                Text(
                    "Under 120 fps: a one-frame flash can be missed. The laptop marks these clips.",
                    style = MaterialTheme.typography.bodySmall,
                    color = scheme.error,
                )
            }
            when (val c = state.camera) {
                CameraState.Closed -> Text("Camera closed", color = scheme.onSurfaceVariant)
                CameraState.Opening -> Text("Opening the camera…", color = scheme.onSurfaceVariant)
                CameraState.Ready -> Text("Waiting for the laptop", color = scheme.onSurfaceVariant)
                is CameraState.Failed -> Text(c.message, color = scheme.error)
                is CameraState.Recording -> {
                    var now by remember(c.runId) { mutableLongStateOf(System.currentTimeMillis()) }
                    LaunchedEffect(c.runId) {
                        while (now < c.startedMs + c.durationMs) {
                            delay(50)
                            now = System.currentTimeMillis()
                        }
                    }
                    Text("Recording ${c.runId}", color = scheme.primary, style = MaterialTheme.typography.bodyMedium)
                    Spacer(Modifier.height(4.dp))
                    LinearWavyProgressIndicator(
                        progress = { ((now - c.startedMs).toFloat() / c.durationMs).coerceIn(0f, 1f) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
            state.note?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = scheme.onSurfaceVariant) }
        }
    }
}
