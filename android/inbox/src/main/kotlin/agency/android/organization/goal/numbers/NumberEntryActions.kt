package agency.android.organization.goal.numbers

import agency.android.client.node.Failure
import agency.android.client.organization.outcomes.*
import androidx.compose.runtime.*
import java.time.LocalDate
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What the last entry of a KPI came to, for its form to say. Nothing of what was typed is kept in it. */
internal sealed interface EntryOutcome {
    /** The node answered with the entry, as it has it. */
    data class Saved(val entry: NumberEntry) : EntryOutcome
    /** What was typed is not one the node takes, said before anything was sent. */
    data class Problem(val problem: NumberProblem) : EntryOutcome
    data class Refused(val status: Int, val reason: String) : EntryOutcome
    data class Failed(val reason: Failure) : EntryOutcome
    /** The answer did not come: the entry may be there. It is not sent again by itself. */
    data object NotKnown : EntryOutcome
}

/** The outcome belongs to the KPI whose form it was made in, so another KPI's form does not say it. */
internal data class EntryResult(val kpi: String, val outcome: EntryOutcome)

/**
 * The owner's entries of numbers, one at a time: a second press while one is under way does nothing, so a double tap cannot make two entries. What was typed is checked first, on the
 * node's day (never the phone's); a write that may have gone out ends the page's read of the numbers (`onEnded`) and bumps [changes], so that the history and the latest number are read again.
 */
internal class NumberEntryActions(private val numbers: OutcomeNumbers, private val org: String, private val scope: CoroutineScope,
    private val reads: CoroutineContext, private val onEnded: () -> Unit) {
    var result by mutableStateOf<EntryResult?>(null)
        private set
    var isWorking by mutableStateOf(false)
        private set
    /** Counts the entries that may have gone out: what shows the numbers reads them again when it changes. */
    var changes by mutableIntStateOf(0)
        private set

    /** Saves what was typed for a KPI: [value] is the number's text in the one form, and none when what was typed reads as no number (the day is checked first, as for any text). */
    fun save(kpi: String, day: LocalDate, value: String?, today: LocalDate) {
        if (isWorking) return
        when (val check = checkNumber(kpi, day, value.orEmpty(), today)) {
            is NumberCheck.Invalid -> result = EntryResult(kpi, EntryOutcome.Problem(check.problem))
            is NumberCheck.Valid -> send(kpi, check.input)
        }
    }

    private fun send(kpi: String, input: NumberInput) {
        isWorking = true
        result = null
        scope.launch {
            val written = withContext(reads) { numbers.enter(org, input) }
            val outcome = outcomeOf(written)
            result = EntryResult(kpi, outcome)
            isWorking = false
            if (outcome is EntryOutcome.Saved || outcome is EntryOutcome.NotKnown) { changes++; onEnded() }
        }
    }

    /** Forgets what the last entry of this KPI came to, once the person goes on with its form; one that is under way is not forgotten. */
    fun clear(kpi: String) { if (!isWorking && result?.kpi == kpi) result = null }

    private fun outcomeOf(write: NumberWrite): EntryOutcome = when (write) {
        is NumberWrite.Done -> EntryOutcome.Saved(write.entry)
        is NumberWrite.Refused -> EntryOutcome.Refused(write.status, write.reason)
        is NumberWrite.Failed -> EntryOutcome.Failed(write.reason)
        NumberWrite.NotKnown -> EntryOutcome.NotKnown
    }
}

/** What the goal tab has to enter and to list the owner's numbers: the source of the history, the entries, and where their reads run. */
internal class NumberControls(val numbers: OutcomeNumbers, val org: String, val actions: NumberEntryActions, val reads: CoroutineContext)

/** The controls of the numbers, or none where the page has no way to write them (not the owner, or an app with no write channel). */
@Composable
internal fun rememberNumberControls(source: OutcomeNumbers?, org: String, reads: CoroutineContext, onEnded: () -> Unit): NumberControls? {
    val scope = rememberCoroutineScope()
    val ended by rememberUpdatedState(onEnded)
    return remember(source, org, reads) { source?.let { NumberControls(it, org, NumberEntryActions(it, org, scope, reads) { ended() }, reads) } }
}
