package agency.android.inbox.item.explanation.page

// The life of one page, from the app's side, as the web's `usePageSession` lives it: waiting until the page is drawn, running while it is, ended when it was stopped (and why), refused when the page could
// not be drawn here at all. Nothing here reads a clock or starts a timer: the screen gives the time, so that every step is a function of what happened and when.

/** How long a page has to be drawn from the moment it is sent, how long a drawn page may go without answering, and how often the owner may load a page again. */
internal const val DRAW_WAIT_MS = 10_000L
internal const val SILENCE_MS = 5_000L
internal const val RELOAD_EVERY_MS = 60_000L

/** Why a page was ended: it did not finish drawing in time, it stopped answering (or its host went), or it tried to move its frame. */
internal enum class EndedBy { SLOW, HUNG, MOVED }

internal sealed interface PagePhase {
    /** Until the page is drawn. */
    data object Waiting : PagePhase
    data object Running : PagePhase
    data class Ended(val reason: EndedBy) : PagePhase
    /** The page could not be drawn here: a rule it needs cannot be kept, or the host could not start it. */
    data object Refused : PagePhase
}

/** One run of one page: where it is, when it was started and when the host last said it was alive. */
internal data class PageRun(val phase: PagePhase, val startedAt: Long, val lastBeatAt: Long) {
    val isFinished: Boolean get() = phase is PagePhase.Ended || phase == PagePhase.Refused

    /** The words the host says: the page is drawn, it is alive, or it tried to move its frame. A finished run takes nothing more, and the other words change nothing here. */
    fun after(word: PageWord, now: Long): PageRun = when {
        isFinished -> this
        word == PageWord.MOVED -> copy(phase = PagePhase.Ended(EndedBy.MOVED))
        word == PageWord.DRAWN && phase == PagePhase.Waiting -> copy(phase = PagePhase.Running, lastBeatAt = now)
        word == PageWord.BEAT && phase == PagePhase.Running -> copy(lastBeatAt = now)
        else -> this
    }

    /** The clock moving on: a page not drawn in time is slow, and a drawn page that has not answered for longer than the silence is hung. */
    fun at(now: Long): PageRun = when {
        phase == PagePhase.Waiting && now - startedAt >= DRAW_WAIT_MS -> copy(phase = PagePhase.Ended(EndedBy.SLOW))
        phase == PagePhase.Running && now - lastBeatAt > SILENCE_MS -> copy(phase = PagePhase.Ended(EndedBy.HUNG))
        else -> this
    }

    /** The host ended the run: with a reason, the page could not be drawn here; with none, the host went away (it died or stopped), which is a page that stopped answering. */
    fun endedBy(reason: PageUnavailable?): PageRun = when {
        isFinished -> this
        reason != null -> copy(phase = PagePhase.Refused)
        else -> copy(phase = PagePhase.Ended(EndedBy.HUNG))
    }

    companion object {
        fun starting(now: Long) = PageRun(PagePhase.Waiting, now, now)
    }
}

/** The seconds left until the page may be loaded again, counted from [since]: never below 0, and a part of a second counts as the whole of it. */
internal fun secondsUntilReload(since: Long, now: Long): Int {
    val leftMs = since + RELOAD_EVERY_MS - now
    return maxOf(0L, (leftMs + 999) / 1_000).toInt()
}

/** The key of the note above the fallback, in the words of the inbox, for a run that is finished; none while it is not. */
internal fun noteKeyOf(phase: PagePhase): String? = when (phase) {
    PagePhase.Refused -> "explanation.pageNotDrawn"
    is PagePhase.Ended -> when (phase.reason) {
        EndedBy.HUNG -> "explanation.pageEnded"
        EndedBy.MOVED -> "explanation.pageMoved"
        EndedBy.SLOW -> "explanation.pageSlow"
    }
    PagePhase.Waiting, PagePhase.Running -> null
}
