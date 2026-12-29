package agency.android.organization.goal

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.ChartKpi
import agency.android.client.organization.ChartTarget
import agency.android.client.organization.targets.*
import androidx.compose.runtime.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** How often what waits for the root key is read again while the tab is open: a change the owner signs at the terminal leaves the page in about this long. */
private const val HELD_READ_MS = 15_000L

/** What a sheet is for: a target for a KPI the unit has none for (one of [choices]), or the unit's own target for [kpi], to change or to take out. */
internal sealed interface SheetMode {
    data class New(val choices: List<ChartKpi>) : SheetMode
    data class Own(val kpi: ChartKpi, val own: ChartTarget) : SheetMode
}

/** What the page asks of a target change: a target set, or one taken out. */
internal sealed interface TargetRequest {
    val kpi: String
    data class Set(override val kpi: String, val value: String, val by: String) : TargetRequest
    data class Clear(override val kpi: String) : TargetRequest
}

/**
 * The owner's offer of a change of this unit's targets, made from the node's answer: the KPIs the definition lists and what waits. While the node has not answered, or where it says no,
 * there is no offer ([rememberTargetControls] gives none). [held] adds the change just asked for until a read lists a change of its KPI.
 */
internal class TargetControls(private val ready: TargetChangesRead.Ready, private val receipt: HeldTargetChange?, private val actions: TargetActions) {
    val held: List<HeldTargetChange> = if (receipt == null || ready.held.any { it.kpi == receipt.kpi }) ready.held else ready.held + receipt
    val outcome: OrgChangeWrite? get() = actions.outcome
    val isWorking: Boolean get() = actions.isWorking

    /** The definition, as the node answered it, lists no KPI. */
    val hasNoKpi: Boolean get() = ready.kpis.isEmpty()

    /** The KPIs a target can be set for: not those the unit has a target for (they have their own button) or has a change held for. */
    fun choices(own: List<ChartTarget>): List<ChartKpi> = ready.kpis.filter { kpi -> own.none { it.kpi == kpi.id } && held.none { it.kpi == kpi.id } }

    /** A KPI by its id, as the chart lists it or else as the definition does. */
    fun kpi(id: String, chartKpis: List<ChartKpi>): ChartKpi? = chartKpis.find { it.id == id } ?: ready.kpis.find { it.id == id }

    fun isHeld(kpi: String): Boolean = held.any { it.kpi == kpi }

    fun send(request: TargetRequest) = actions.send(request)
    fun clear() = actions.clear()
}

/** One request at a time: a second press while one is under way does nothing. A held answer starts the line of the change; any answer reads what waits again. */
internal class TargetActions(private val source: UnitTargetChanges, private val org: String, private val unit: String,
    private val scope: kotlinx.coroutines.CoroutineScope, private val reads: CoroutineContext, private val onAnswered: (TargetRequest, OrgChangeWrite) -> Unit) {
    var outcome by mutableStateOf<OrgChangeWrite?>(null)
        private set
    var isWorking by mutableStateOf(false)
        private set

    fun send(request: TargetRequest) {
        if (isWorking) return
        isWorking = true
        outcome = null
        scope.launch {
            val answer = withContext(reads) {
                when (request) {
                    is TargetRequest.Set -> source.set(org, unit, request.kpi, request.value, request.by)
                    is TargetRequest.Clear -> source.clear(org, unit, request.kpi)
                }
            }
            outcome = answer
            isWorking = false
            onAnswered(request, answer)
        }
    }

    fun clear() { if (!isWorking) outcome = null }
}

/** The change just asked for, as a line of what waits, until the node lists it itself. */
internal fun receiptOf(request: TargetRequest): HeldTargetChange = when (request) {
    is TargetRequest.Set -> HeldTargetChange("received", request.kpi, isClear = false, request.value, request.by)
    is TargetRequest.Clear -> HeldTargetChange("received", request.kpi, isClear = true)
}

/**
 * The offer for the owner, read while the tab is shown and again every [HELD_READ_MS] while the page is in front: none without a source (not the owner, or a node without
 * `targetChanges`), none until the node answers, and none once it says no. `onChartStale` reads the org chart again when what the chart shows may have changed: a change that
 * stopped waiting (signed, refused or lapsed), and one the root key signed at once. A new [revision] reads again at once: the definition gained a KPI.
 */
@Composable
internal fun rememberTargetControls(source: UnitTargetChanges?, org: String, unit: String, isShown: Boolean, reads: CoroutineContext,
    revision: Int = 0, onChartStale: () -> Unit): TargetControls? {
    if (source == null) return null
    val scope = rememberCoroutineScope()
    var read by remember(source, org, unit) { mutableStateOf<TargetChangesRead?>(null) }
    var receipt by remember(source, org, unit) { mutableStateOf<HeldTargetChange?>(null) }
    var attempt by remember(source, org, unit) { mutableIntStateOf(0) }
    val stale by rememberUpdatedState(onChartStale)
    val actions = remember(source, org, unit) {
        TargetActions(source, org, unit, scope, reads) { request, answer ->
            if (answer is OrgChangeWrite.Held) receipt = receiptOf(request)
            if (answer is OrgChangeWrite.Changed) stale()
            attempt++
        }
    }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(source, org, unit, isShown, attempt, revision, lifecycle) {
        if (!isShown) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (read != TargetChangesRead.Denied) {
                val answer = withContext(reads) { source.read(org, unit) }
                val before = (read as? TargetChangesRead.Ready)?.held.orEmpty()
                // A read that fails after one that answered keeps what was answered: the lines of what waits do not go because one read did not come.
                read = if (answer is TargetChangesRead.Failed && read is TargetChangesRead.Ready) read else answer
                if (answer is TargetChangesRead.Ready) {
                    if (receipt?.let { mine -> answer.held.any { it.kpi == mine.kpi } } == true) receipt = null
                    if (before.any { gone -> answer.held.none { it.id == gone.id } }) stale()
                }
                delay(HELD_READ_MS)
            }
        }
    }
    val ready = read as? TargetChangesRead.Ready ?: return null
    return TargetControls(ready, receipt, actions)
}
