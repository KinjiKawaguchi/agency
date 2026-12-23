package agency.android.app.patterns

import android.content.res.AssetManager
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.util.regex.Pattern
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * A step of `tools/notices_emulator.py`: compiles every pattern written in the main sources with this device's `Pattern`, which refuses constructs the JVM's takes,
 * so the unit tests do not find them. The test APK carries the sources as assets.
 */
@RunWith(AndroidJUnit4::class)
class WrittenPatternsTest {
    @Test fun everyWrittenPatternCompilesOnThisDevice() {
        val patterns = writtenPatterns(sourcesUnder(InstrumentationRegistry.getInstrumentation().context.assets, "agency"))
        // The reading still finds them: without this an empty list would pass.
        assertTrue("only ${patterns.size} patterns were read", patterns.size > 20)
        val refused = patterns.mapNotNull { written ->
            runCatching { Pattern.compile(written.pattern) }.exceptionOrNull()?.let { "${written.place}: ${written.pattern}: ${it.message}" }
        }
        assertEquals("patterns this device refuses", "", refused.joinToString("\n"))
    }

    private fun sourcesUnder(assets: AssetManager, path: String): Map<String, String> {
        val children = assets.list(path).orEmpty()
        if (children.isNotEmpty()) return children.flatMap { sourcesUnder(assets, "$path/$it").entries }.associate { it.key to it.value }
        if (!path.endsWith(".kt")) return emptyMap()
        return mapOf(path to assets.open(path).bufferedReader().use { it.readText() })
    }
}
