package agency.android.organization.goal.numbers

import agency.android.client.node.Failure
import agency.android.client.organization.outcomes.NumberProblem
import agency.android.client.organization.outcomes.OutcomeKpi
import agency.android.organization.outcomes.OutcomeUi
import agency.android.organization.plugins.failureTail
import agency.android.organization.plugins.refusalTail
import java.time.LocalDate

/**
 * What an entry says to the owner, in the web's words: the entry as the node has it when it saved; the mistake when what was typed is not one the node takes; the form's own sentence for a
 * full measure (409) and for one who is not the owner (403); the node's reason for a 400 and the web's sentence of the status for any other refusal; and that it is not known whether it took
 * effect when the answer did not come.
 */
internal fun entryText(outcome: EntryOutcome, kpi: OutcomeKpi, ui: OutcomeUi): String = when (outcome) {
    is EntryOutcome.Saved -> ui.words.text("outcomes.enter.saved", "value" to ui.format.value(kpi, outcome.entry.value), "date" to ui.format.day(LocalDate.parse(outcome.entry.date)))
    is EntryOutcome.Problem -> ui.words.text(if (outcome.problem == NumberProblem.DATE) "outcomes.enter.problems.date" else "outcomes.enter.problems.value")
    is EntryOutcome.Refused -> when (outcome.status) {
        409 -> ui.words.text("outcomes.enter.full")
        403 -> ui.words.text("outcomes.enter.forbidden")
        else -> refusalTail(outcome.status, outcome.reason, ui.words)
    }
    is EntryOutcome.Failed -> if (outcome.reason == Failure.NOT_ADMITTED) ui.words.text("app.write.signInExpired") else failureTail(outcome.reason, ui.words)
    EntryOutcome.NotKnown -> ui.words.text("plugins.write.notKnown")
}
