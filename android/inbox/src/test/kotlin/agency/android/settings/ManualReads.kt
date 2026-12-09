package agency.android.settings

import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.Executor
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.asCoroutineDispatcher

/** The context a read runs in, held by the test: a read waits in the queue until [runAll], so that nothing in a test waits on the wall clock. */
internal class ManualReads {
    private val queue = ConcurrentLinkedQueue<Runnable>()
    val context: CoroutineContext = Executor { queue.add(it) }.asCoroutineDispatcher()
    fun runAll() { while (true) (queue.poll() ?: return).run() }
}
