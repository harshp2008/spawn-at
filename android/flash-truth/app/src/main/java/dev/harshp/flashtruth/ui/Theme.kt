package dev.harshp.flashtruth.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

// The brand green of UScreen Pro (UScreen/android/app/src/main/java/com/uscreen/ui/Theme.kt) in
// place of Material's default blue: primary #34D399 on dark, #047857 on light, with UScreen's
// green-tinted containers and surfaces. Roles follow the M3 colour roles one for one.

private val Dark = darkColorScheme(
    primary = Color(0xFF34D399),
    onPrimary = Color(0xFF00382A),
    primaryContainer = Color(0xFF183F2C),
    onPrimaryContainer = Color(0xFFCFE9DB),
    secondary = Color(0xFFCFE9DB),
    onSecondary = Color(0xFF0B2A1D),
    secondaryContainer = Color(0xFF2F4A3C),
    onSecondaryContainer = Color(0xFFCFE9DB),
    tertiary = Color(0xFF8FD6A3),
    onTertiary = Color(0xFF0B2A1D),
    background = Color(0xFF0C1513),
    onBackground = Color(0xFFDBE5E0),
    surface = Color(0xFF0C1513),
    onSurface = Color(0xFFDBE5E0),
    surfaceVariant = Color(0xFF3A4A45),
    onSurfaceVariant = Color(0xFFB8CBC4),
    surfaceContainerLowest = Color(0xFF0C1513),
    surfaceContainerLow = Color(0xFF141D1B),
    surfaceContainer = Color(0xFF18211F),
    surfaceContainerHigh = Color(0xFF232E2B),
    surfaceContainerHighest = Color(0xFF3A4A45),
    outline = Color(0xFF85968F),
    outlineVariant = Color(0xFF3A4A45),
    error = Color(0xFFFFB4AB),
    onError = Color(0xFF690005),
    errorContainer = Color(0xFF93000A),
    onErrorContainer = Color(0xFFFFDAD6),
)

private val Light = lightColorScheme(
    primary = Color(0xFF047857),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFDCEDE3),
    onPrimaryContainer = Color(0xFF0B2A1D),
    secondary = Color(0xFF0B2A1D),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFC9EBD9),
    onSecondaryContainer = Color(0xFF0B2A1D),
    tertiary = Color(0xFF1B6B3A),
    onTertiary = Color(0xFFFFFFFF),
    background = Color(0xFFF5FBF7),
    onBackground = Color(0xFF141D1B),
    surface = Color(0xFFF5FBF7),
    onSurface = Color(0xFF141D1B),
    surfaceVariant = Color(0xFFD4E7E0),
    onSurfaceVariant = Color(0xFF3A4A45),
    surfaceContainerLowest = Color(0xFFFFFFFF),
    surfaceContainerLow = Color(0xFFECF6F1),
    surfaceContainer = Color(0xFFE6F0EC),
    surfaceContainerHigh = Color(0xFFDDEBE5),
    surfaceContainerHighest = Color(0xFFD4E7E0),
    outline = Color(0xFF6B7C75),
    outlineVariant = Color(0xFFB8CBC4),
    error = Color(0xFFBA1A1A),
    onError = Color(0xFFFFFFFF),
    errorContainer = Color(0xFFFFDAD6),
    onErrorContainer = Color(0xFF410002),
)

/** Material 3 Expressive: the expressive motion scheme, the default M3 type scale and shapes. */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun FlashTruthTheme(content: @Composable () -> Unit) {
    MaterialExpressiveTheme(
        colorScheme = if (isSystemInDarkTheme()) Dark else Light,
        motionScheme = MotionScheme.expressive(),
        shapes = Shapes(),
        typography = Typography(),
        content = content,
    )
}
