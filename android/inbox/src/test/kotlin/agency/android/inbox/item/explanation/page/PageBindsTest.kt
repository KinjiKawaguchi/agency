package agency.android.inbox.item.explanation.page

import android.content.ComponentName
import android.content.ContextWrapper
import android.content.ServiceConnection
import android.os.IBinder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit.SECONDS
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class PageBindsTest {
    private class BindingContext(private val onUnbind: (ServiceConnection) -> Unit) : ContextWrapper(null) {
        override fun unbindService(connection: ServiceConnection) = onUnbind(connection)
    }

    private fun link() = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, service: IBinder) = Unit
        override fun onServiceDisconnected(name: ComponentName) = Unit
    }

    @Test fun returnsWhileTheSystemIsStillUnbinding() {
        val entered = CountDownLatch(1)
        val allowFinish = CountDownLatch(1)
        val finished = CountDownLatch(1)
        val context = BindingContext {
            entered.countDown()
            assertTrue(allowFinish.await(5, SECONDS))
            finished.countDown()
        }

        try {
            PageBinds.unbind(context, link())
            assertTrue(entered.await(5, SECONDS))
            assertEquals(1L, finished.count)
        } finally {
            allowFinish.countDown()
        }
        assertTrue(finished.await(5, SECONDS))
    }

    @Test fun aConnectionThatWasNotBoundStopsNothing() {
        val worker = LinkedBlockingQueue<Thread>()
        val thrown = LinkedBlockingQueue<Throwable>()
        val before = Thread.getDefaultUncaughtExceptionHandler()
        // An exception that leaves a worker ends the app.
        Thread.setDefaultUncaughtExceptionHandler { _, error -> thrown.add(error) }
        try {
            PageBinds.unbind(BindingContext { worker.add(Thread.currentThread()); throw IllegalArgumentException("not bound") }, link())
            checkNotNull(worker.poll(5, SECONDS)).join(SECONDS.toMillis(5))
        } finally {
            Thread.setDefaultUncaughtExceptionHandler(before)
        }
        assertEquals(emptyList<Throwable>(), thrown.toList())
    }
}
