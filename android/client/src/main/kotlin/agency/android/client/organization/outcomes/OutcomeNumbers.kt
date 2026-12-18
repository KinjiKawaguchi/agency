package agency.android.client.organization.outcomes

import agency.android.client.node.Failure
import java.math.BigDecimal
import java.time.LocalDate

/**
 * The numbers of the org's KPIs that the owner enters, and the history of each (docs/protocol.md, "Outcomes"): read from and written to the admitted home node only, by the owner
 * alone. Nothing of an entry is kept here beyond the call: they are business numbers that stay on the owner's node.
 */
interface OutcomeNumbers {
    /** `GET /api/orgs/<org>/outcomes/observations?kpi=<id>&limit=100`: every number entered for the KPI, newest first, the ones a later entry for the same day replaced included. */
    fun history(org: String, kpi: String): NumberHistoryRead

    /** `POST /api/orgs/<org>/outcomes/observations`: one number for one day. Append-only and not repeatable: a second one for the day wins and the first stays in the history. */
    fun enter(org: String, input: NumberInput): NumberWrite
}

/**
 * What is sent: the KPI, the day and the number, and nothing else (the node sets who and when; a note and a connector are not sent). The number is the decimal as it was written,
 * not a floating-point number, so that what is typed is what the node is given.
 */
data class NumberInput(val kpi: String, val date: LocalDate, val value: BigDecimal)

/** A number the node has for a KPI and a day, as it answered: [enteredAt] tells which of two for the same day is the later. */
data class NumberEntry(val kpi: String, val date: String, val value: Double, val enteredAt: String)

sealed interface NumberHistoryRead {
    data class Ready(val entries: List<NumberEntry>) : NumberHistoryRead
    /** Nothing to show: a guest, an org of no account, or a node that answered 403 or 404 (not the owner's numbers). */
    data object Denied : NumberHistoryRead
    data class Failed(val reason: Failure) : NumberHistoryRead
}

/**
 * What a write came to. [Done] holds the entry as the node answered it, for the KPI and the day asked; [Refused] is the node's refusal (its status and its reason, made printable);
 * [Failed] is a write that did not take: nothing was sent, or the node did not take it; [NotKnown] is a write whose answer did not come, or came as another entry than the one asked:
 * it may have taken effect, so the app does not send it again by itself.
 */
sealed interface NumberWrite {
    data class Done(val entry: NumberEntry) : NumberWrite
    data class Refused(val status: Int, val reason: String) : NumberWrite
    data class Failed(val reason: Failure) : NumberWrite
    data object NotKnown : NumberWrite
}
