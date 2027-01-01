package agency.android.client.reading

/**
 * What a screen has of a read of the node: nothing yet, part of it, a failure, or all of it. The same four cases, by the
 * same names, as the web's `Reading` (`web/src/shared/reading/reading.ts`) and the Apple apps' (`AgencyModel/Reading`).
 *
 * A count and an empty line ("no requests", "no tasks") are true only of the whole, so only [Complete] has a `value`; the
 * part a [Partial] holds is `readSoFar`, a name that says it is not the whole, and [countOf] is a number only of
 * [Complete]. `ReadingGuardTest` (in `:app`) keeps a screen from holding a read in a state of its own, and from drawing
 * a count or an empty line from `readSoFar`.
 */
sealed interface Reading<out T, out Part> {
    /** Nothing is answered yet. */
    data object Loading : Reading<Nothing, Nothing>

    /** Some of it is answered: [readSoFar] is not the whole, and [missing] says which part is not and why. */
    data class Partial<out T, out Part>(val readSoFar: T, val missing: List<Missing<Part>>) : Reading<T, Part>

    /** The read failed, every part of it. */
    data class Unreadable<out Part>(val failures: List<Failure<Part>>) : Reading<Nothing, Part>

    /** All of it, and the words of a later read that failed while this one is still shown. */
    data class Complete<out T>(val value: T, val refreshFailed: String? = null) : Reading<T, Nothing>
}

/** A part of a read that is not yet whole, and why. */
data class Missing<out Part>(val part: Part, val state: MissingState, val why: String? = null)

/** How a part is missing: not answered yet, failed, or answered with an answer that says it is cut. */
enum class MissingState { Loading, Unreadable, Partial }

/** A read that failed: the words of the failure, which part (when the read has parts), and the failure itself. */
data class Failure<out Part>(val why: String, val part: Part? = null, val cause: Throwable? = null)

/** A count of the whole, and no number for any other case: a screen shows its loading or failure there instead. */
fun <T> Reading<T, *>.countOf(count: (T) -> Int): Int? = (this as? Reading.Complete<T>)?.let { count(it.value) }

/** The same case with its content changed: a [Partial] stays partial and an [Unreadable] stays unreadable. */
fun <T, U, Part> Reading<T, Part>.map(transform: (T) -> U): Reading<U, Part> = when (this) {
    Reading.Loading -> Reading.Loading
    is Reading.Partial -> Reading.Partial(transform(readSoFar), missing)
    is Reading.Unreadable -> this
    is Reading.Complete -> Reading.Complete(transform(value), refreshFailed)
}

/** A part of a read in parts, and what was read of it. */
data class PartRead<out Part, out T>(val part: Part, val value: T)

/**
 * The reading of a read in parts (a team each): whole only when every part is; [Reading.Partial] naming each part that is
 * missing and why; [Reading.Loading] while no part is read and any is still asked; [Reading.Unreadable] once every part
 * has failed. A read of no parts is whole.
 */
fun <Part, T> readingOfParts(parts: List<Pair<Part, Reading<T, *>>>): Reading<List<PartRead<Part, T>>, Part> {
    val read = parts.mapNotNull { (part, reading) -> readOf(reading)?.let { PartRead(part, it) } }
    val missing = parts.mapNotNull { (part, reading) -> missingOf(part, reading) }
    val failures = parts.flatMap { (part, reading) -> failuresOf(part, reading) }
    val isAsking = parts.any { (_, reading) -> reading == Reading.Loading }
    return when {
        missing.isEmpty() -> Reading.Complete(read)
        read.isEmpty() && isAsking -> Reading.Loading
        read.isEmpty() -> Reading.Unreadable(failures)
        else -> Reading.Partial(read, missing)
    }
}

private fun <T> readOf(reading: Reading<T, *>): T? = when (reading) {
    is Reading.Complete -> reading.value
    is Reading.Partial -> reading.readSoFar
    else -> null
}

private fun <Part> missingOf(part: Part, reading: Reading<*, *>): Missing<Part>? = when (reading) {
    Reading.Loading -> Missing(part, MissingState.Loading)
    is Reading.Partial -> Missing(part, MissingState.Partial)
    is Reading.Unreadable -> Missing(part, MissingState.Unreadable, reading.failures.firstOrNull()?.why)
    is Reading.Complete -> null
}

private fun <Part> failuresOf(part: Part, reading: Reading<*, *>): List<Failure<Part>> =
    (reading as? Reading.Unreadable)?.failures.orEmpty().map { Failure(it.why, part, it.cause) }
