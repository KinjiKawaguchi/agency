package agency.android.inbox

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/** The web's hold colour for a warning the reader can resolve. */
internal val LocalInboxWarningColor = staticCompositionLocalOf { Color(0xFFA8690A) }

/** A white embedded page needs a stronger boundary against the dark surface. */
internal val LocalInboxMockBorderColor = staticCompositionLocalOf { Color(0xFFDCDFE5) }

/** The inbox uses the web's neutral surfaces and signature accent. */
@Composable
fun InboxTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val ink = if (dark) Color(0xFFEEF0F3) else Color(0xFF121418)
    val background = if (dark) Color(0xFF0C0D10) else Color(0xFFECEEF1)
    val panel = if (dark) Color(0xFF15171B) else Color.White
    val raised = if (dark) Color(0xFF1C1E23) else Color(0xFFF5F6F8)
    val seal = if (dark) Color(0xFFF0604A) else Color(0xFFCF3A2A)
    val colors = (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = ink, onPrimary = panel, primaryContainer = seal.copy(alpha = if (dark) .14f else .09f),
        secondary = ink, onSecondary = panel, secondaryContainer = raised, onSecondaryContainer = ink,
        tertiary = seal, background = background, onBackground = ink,
        surface = panel, onSurface = ink, surfaceVariant = raised,
        surfaceContainer = panel, surfaceContainerLowest = panel, surfaceContainerLow = panel,
        surfaceContainerHigh = raised, surfaceContainerHighest = raised,
        onSurfaceVariant = if (dark) Color(0xFFB0B6C1) else Color(0xFF424853),
        outline = if (dark) Color(0xFF3A3E48) else Color(0xFFC3C8D1),
        outlineVariant = if (dark) Color(0xFF262930) else Color(0xFFDCDFE5),
    )
    CompositionLocalProvider(
        LocalInboxWarningColor provides if (dark) Color(0xFFE0A23C) else Color(0xFFA8690A),
        LocalInboxMockBorderColor provides if (dark) colors.outline else colors.outlineVariant,
    ) {
        MaterialTheme(colorScheme = colors) { Surface(color = colors.background, content = content) }
    }
}
