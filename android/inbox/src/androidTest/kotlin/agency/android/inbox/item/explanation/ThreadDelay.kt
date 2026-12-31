package agency.android.inbox.item.explanation

/** The protocol's limit on a page holding up the app's main thread. */
internal const val STALL_LIMIT_MS = 100L

/** The half-open interval from when a wakeup was due until the thread actually ran, on the uptime clock. */
internal data class Delay(val due: Long, val ran: Long, val cpuMillis: Long = 0) {
    val millis get() = ran - due
    fun overlap(other: Delay): Long = (minOf(ran, other.ran) - maxOf(due, other.due)).coerceAtLeast(0)

    // Main CPU since the previous beat can include work before the deadline. Charge all of it to the app,
    // up to the measured lateness, so a busy main thread starving the control cannot excuse its own delay.
    fun sharedWith(reference: List<Delay>): Long =
        minOf(reference.sumOf(::overlap), (millis - cpuMillis).coerceAtLeast(0))
}

internal data class ThreadDelay(val main: Delay, val shared: Long, val stack: String?) {
    val appMillis get() = main.millis - shared
    val stalled get() = appMillis >= STALL_LIMIT_MS

    override fun toString() = "uptime ${main.due}..${main.ran} ms, late ${main.millis} ms, cpu ${main.cpuMillis} ms, shared $shared ms, " +
        "app $appMillis ms, main: ${stack ?: "no sample during delay"}"
}

/** The reference thread sleeps once at a time. Its late intervals are disjoint. Compare each main delay separately, before taking the worst. */
internal fun worstDelay(main: List<Delay>, reference: List<Delay>, stacks: Map<Long, String>): ThreadDelay? =
    main.map { delay -> ThreadDelay(delay, delay.sharedWith(reference), stacks[delay.due]) }
        .maxByOrNull { it.appMillis }
