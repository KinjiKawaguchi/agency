package agency.android.app.page

import agency.android.app.AgencyApplication
import java.lang.reflect.Modifier
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The process that draws a request's page is started with the app's package, so that the application class is built in it too. It must hold and do nothing at start: every piece of state is
 * built on first use in the process that asks for it, and no startup hook runs.
 */
class AgencyApplicationStartTest {
    private val application = AgencyApplication::class.java

    @Test fun everyFieldOfTheApplicationIsBuiltOnFirstUse() {
        val fields = application.declaredFields.filter { !Modifier.isStatic(it.modifiers) }
        assertTrue("the application has no state at all", fields.isNotEmpty())
        assertEquals(emptyList<String>(), fields.map { it.name }.filter { !it.endsWith("\$delegate") })
    }

    @Test fun theApplicationRunsNothingAtStart() {
        val hooks = setOf("onCreate", "attachBaseContext", "onConfigurationChanged", "onLowMemory", "onTrimMemory")
        assertEquals(emptyList<String>(), application.declaredMethods.map { it.name }.filter { it in hooks })
    }
}
