package agency.android.app.settings.node

import agency.android.app.admission.NodeFactsHomeNode
import agency.android.client.node.NodeFailure
import agency.android.client.reading.Failure
import agency.android.client.reading.Reading
import androidx.compose.runtime.*
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The node's version, read once when it is asked for: a bar until the node has answered, then its text or that it could not be read. */
@Composable
internal fun rememberNodeVersion(facts: NodeFactsHomeNode, io: CoroutineContext = Dispatchers.IO): Reading<String, Nothing> {
    var reading by remember(facts) { mutableStateOf<Reading<String, Nothing>>(Reading.Loading) }
    LaunchedEffect(facts) { reading = readNodeVersion(facts, io) }
    return reading
}

internal suspend fun readNodeVersion(facts: NodeFactsHomeNode, io: CoroutineContext): Reading<String, Nothing> = withContext(io) {
    try {
        Reading.Complete(facts.nodeVersion())
    } catch (cancelled: CancellationException) {
        throw cancelled
    } catch (failure: NodeFailure) {
        Reading.Unreadable(listOf(Failure(failure.reason.name, cause = failure)))
    } catch (failure: Exception) {
        Reading.Unreadable(listOf(Failure("UNREADABLE", cause = failure)))
    }
}
