package agency.android.inbox.item.explanation.page

import android.content.ComponentName
import android.content.ContextWrapper
import android.content.ServiceConnection
import android.os.IBinder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit.MILLISECONDS
import java.util.concurrent.TimeUnit.SECONDS
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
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

    @Test fun unbindsInOrderWithoutOverlapping() {
        val first = link()
        val second = link()
        val entered = LinkedBlockingQueue<ServiceConnection>()
        val allowFinish = CountDownLatch(1)
        val context = BindingContext { connection ->
            entered.add(connection)
            if (connection === first) assertTrue(allowFinish.await(5, SECONDS))
        }

        try {
            PageBinds.unbind(context, first)
            PageBinds.unbind(context, second)
            assertSame(first, entered.poll(5, SECONDS))
            assertNull(entered.poll(100, MILLISECONDS))
        } finally {
            allowFinish.countDown()
        }
        assertSame(second, entered.poll(5, SECONDS))
    }

    @Test fun ignoresAnUnboundConnectionAndKeepsTheWorker() {
        val missing = link()
        val workers = LinkedBlockingQueue<Thread>()
        val context = BindingContext { connection ->
            workers.add(Thread.currentThread())
            if (connection === missing) throw IllegalArgumentException("not bound")
        }

        PageBinds.unbind(context, missing)
        PageBinds.unbind(context, link())
        val worker = workers.poll(5, SECONDS)
        assertNotNull(worker)
        assertSame(worker, workers.poll(5, SECONDS))
    }
}
