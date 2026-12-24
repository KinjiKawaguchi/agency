package agency.android.organization.goal

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.kpis.*
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** How often what waits for the root key is read again while it is shown, as the targets' is. */
private const val HELD_READ_MS = 15_000L

/** The owner's offer of a new KPI, made once the node has answered what waits. [held] adds the KPI just asked for until a read lists one of its name. */
internal class KpiAddControls(ready: List<HeldKpi>, receipt: HeldKpi?, private val actions: KpiAddActions) {
    val held: List<HeldKpi> = if (receipt == null || ready.any { it.label == receipt.label }) ready else ready + receipt
    val outcome: OrgChangeWrite? get() = actions.outcome
    val isWorking: Boolean get() = actions.isWorking

    fun send(kpi: NewKpi) = actions.send(kpi)
    fun clear() = actions.clear()
}

/** One request at a time: a second press while one is under way does nothing. */
internal class KpiAddActions(private val source: OrgKpiAdds, private val org: String, private val scope: kotlinx.coroutines.CoroutineScope,
    private val reads: CoroutineContext, private val onAnswered: (NewKpi, OrgChangeWrite) -> Unit) {
    var outcome by mutableStateOf<OrgChangeWrite?>(null)
        private set
    var isWorking by mutableStateOf(false)
        private set

    fun send(kpi: NewKpi) {
        if (isWorking) return
        isWorking = true
        outcome = null
        scope.launch {
            val answer = withContext(reads) { source.add(org, kpi) }
            outcome = answer
            isWorking = false
            onAnswered(kpi, answer)
        }
    }

    fun clear() { if (!isWorking) outcome = null }
}

/**
 * The offer for the owner, read while it is shown and again every [HELD_READ_MS] while the page is in front: none without a source (not the owner, or a node without `kpiChanges`),
 * none until the node answers, and none once it says no. `onAdded` is told of a KPI the root key signed at once.
 */
@Composable
internal fun rememberKpiAddControls(source: OrgKpiAdds?, org: String, isShown: Boolean, reads: CoroutineContext, onAdded: () -> Unit): KpiAddControls? {
    if (source == null) return null
    val scope = rememberCoroutineScope()
    var read by remember(source, org) { mutableStateOf<HeldKpisRead?>(null) }
    var receipt by remember(source, org) { mutableStateOf<HeldKpi?>(null) }
    var attempt by remember(source, org) { mutableIntStateOf(0) }
    val added by rememberUpdatedState(onAdded)
    val actions = remember(source, org) {
        KpiAddActions(source, org, scope, reads) { kpi, answer ->
            if (answer is OrgChangeWrite.Held) receipt = HeldKpi("received", kpi.label)
            if (answer is OrgChangeWrite.Changed) added()
            attempt++
        }
    }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, isShown, attempt, lifecycle) {
        if (!isShown) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (read != HeldKpisRead.Denied) {
                val answer = withContext(reads) { source.held(org) }
                // A read that fails after one that answered keeps what was answered.
                read = if (answer is HeldKpisRead.Failed && read is HeldKpisRead.Ready) read else answer
                if (answer is HeldKpisRead.Ready && receipt?.let { mine -> answer.held.any { it.label == mine.label } } == true) receipt = null
                delay(HELD_READ_MS)
            }
        }
    }
    val ready = read as? HeldKpisRead.Ready ?: return null
    return KpiAddControls(ready.held, receipt, actions)
}
