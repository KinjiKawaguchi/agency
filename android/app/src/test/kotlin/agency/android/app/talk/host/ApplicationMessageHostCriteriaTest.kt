package agency.android.app.talk.host

import agency.android.app.AgencyApplication
import agency.android.app.MainActivity
import agency.android.app.desk.HostModel
import agency.android.app.talk.storage.TalkStorageTestApplication
import androidx.lifecycle.ViewModelProvider
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], application = TalkStorageTestApplication::class)
class ApplicationMessageHostCriteriaTest {
    @Test fun independentActivityInstancesUseOneHostAndDestroyingOneDoesNotEndIt() {
        val first = Robolectric.buildActivity(MainActivity::class.java).setup()
        val second = Robolectric.buildActivity(MainActivity::class.java).setup()
        try {
            val one = host(first.get())
            val two = host(second.get())
            assertSame(one, two)
            first.pause().stop().destroy()
            assertSame(two, host(second.get()))
        } finally { second.pause().stop().destroy() }
    }

    private fun host(activity: MainActivity): HostModel {
        val app = activity.application as AgencyApplication
        val accessor = app.javaClass.methods.singleOrNull { it.name.startsWith("getHostModel") }
        return if (accessor == null) ViewModelProvider(activity)[HostModel::class.java]
            else accessor.invoke(app) as HostModel
    }
}
