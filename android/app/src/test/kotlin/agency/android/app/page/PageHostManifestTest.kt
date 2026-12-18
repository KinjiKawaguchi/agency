package agency.android.app.page

import android.content.ComponentName
import android.content.pm.PackageManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** The process that draws a request's page, as the app's merged manifest declares it: in a process of its own, not exported, and the only component in it. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class PageHostManifestTest {
    private val context = RuntimeEnvironment.getApplication()
    private val host = ComponentName(context.packageName, "agency.android.inbox.item.explanation.page.PageHostService")

    @Test fun theHostRunsInAProcessOfItsOwnAndIsNotExported() {
        val info = context.packageManager.getServiceInfo(host, 0)
        assertEquals("${context.packageName}:page", info.processName)
        assertFalse(info.exported)
        assertNull(info.permission)
    }

    @Test fun nothingElseOfTheAppRunsInThatProcess() {
        val flags = PackageManager.GET_SERVICES or PackageManager.GET_ACTIVITIES or PackageManager.GET_RECEIVERS or PackageManager.GET_PROVIDERS
        val info = context.packageManager.getPackageInfo(context.packageName, flags)
        val components = listOfNotNull(info.services, info.activities, info.receivers, info.providers).flatMap { it.toList() }
        val inHostProcess = components.filter { it.processName == "${context.packageName}:page" }.map { it.name }
        assertEquals(listOf(host.className), inHostProcess)
        assertTrue(components.any { it.processName == context.packageName })
    }
}
