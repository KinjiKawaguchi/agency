package agency.android.client.metrics

import agency.android.client.node.*
import java.time.Instant
import kotlinx.serialization.json.*

internal const val MOST_SERIES = 2000
internal const val MOST_HOURS = 24 * 7
internal const val MOST_OBJECTIVES = 200
internal const val MOST_NAME = 200

/**
 * The node's answer to `GET /api/metrics`, read whole before anything is drawn: a number that is not a finite non-negative one, a list that is not a list, a series whose buckets do not add up
 * to its count (or that has more errors than calls), an hour whose buckets deny its count, a list longer than its bound, or a repeated hour refuses the answer (`INVALID_RESPONSE`), so that a
 * percentile is never shown that its own buckets deny. A kind of series this client does not know is left out, and a state of an objective it does not know is [ObjectiveState.UNKNOWN]. Nothing is
 * filled in: a missing percentile stays missing, and a name is made printable and cut.
 */
internal fun readMetrics(body: String): Metrics {
    val answer = decode<JsonObject>(body)
    val budget = answer["budget"].takeIf { answer.present("budget") }?.obj()?.number("inNodeReadP95Ms")
    return Metrics(
        from = answer.time("from"), until = answer.time("until"), generatedAt = answer.time("generatedAt"),
        budgetInNodeReadP95Ms = budget,
        objectives = optionalList(answer, "objectives", MOST_OBJECTIVES).map(::objective),
        series = answer.list("series", MOST_SERIES).mapNotNull(::series),
    )
}

private fun optionalList(raw: JsonObject, key: String, most: Int): JsonArray = if (raw.present(key)) raw.list(key, most) else JsonArray(emptyList())

private fun objective(element: JsonElement): Objective {
    val raw = element.obj()
    return Objective(
        group = raw.label("group", MOST_NAME), p95Ms = raw.number("p95Ms"),
        state = when ((raw["state"] as? JsonPrimitive)?.takeIf { it.isString }?.content) {
            "met" -> ObjectiveState.MET
            "notMet" -> ObjectiveState.NOT_MET
            "undetermined" -> ObjectiveState.UNDETERMINED
            else -> ObjectiveState.UNKNOWN
        },
        measuredP95Ms = raw.optionalNumber("measuredP95Ms"),
    )
}

/** A series of a kind this client does not know is none: it could not be placed in any table. */
private fun series(element: JsonElement): LatencySeries? {
    val raw = element.obj()
    val kind = when ((raw["kind"] as? JsonPrimitive)?.takeIf { it.isString }?.content) {
        "serve" -> SeriesKind.SERVE
        "call" -> SeriesKind.CALL
        "client" -> SeriesKind.CLIENT
        else -> return null
    }
    val total = raw.whole("count")
    val buckets = buckets(raw.list("buckets", BUCKET_COUNT), total)
    val errors = raw.whole("errors")
    requireNode(errors <= total)
    return LatencySeries(
        kind = kind, name = raw.label("name", MOST_NAME), status = raw.label("status", MOST_NAME), group = raw.label("group", MOST_NAME),
        peer = if (raw.present("peer")) raw.label("peer", MOST_NAME) else null,
        client = if (raw.present("client")) raw.label("client", MOST_NAME) else null,
        isInNodeRead = kind == SeriesKind.SERVE && (raw["isInNodeRead"] as? JsonPrimitive)?.let { !it.isString && it.booleanOrNull == true } == true,
        count = total, errors = errors, sumMs = raw.number("sumMs"), buckets = buckets,
        p50Ms = raw.optionalNumber("p50Ms"), p95Ms = raw.optionalNumber("p95Ms"), p99Ms = raw.optionalNumber("p99Ms"),
        byHour = optionalList(raw, "byHour", MOST_HOURS).map(::hour).also { hours -> requireNode(hours.map { it.hour }.distinct().size == hours.size) },
    )
}

private fun hour(element: JsonElement): HourSeries {
    val raw = element.obj()
    val total = raw.whole("count")
    val buckets = if (raw.present("buckets")) buckets(raw.list("buckets", BUCKET_COUNT), total) else null
    return HourSeries(raw.time("hour"), total, raw.whole("errors").also { requireNode(it <= total) }, raw.optionalNumber("p95Ms"), buckets)
}

/** [BUCKET_COUNT] counts that add up to [total]: counts that deny the number they belong to would give a percentile their own numbers deny. */
private fun buckets(list: JsonArray, total: Long): List<Long> {
    requireNode(list.size == BUCKET_COUNT)
    val counts = list.map { it.whole() }
    requireNode(counts.sum() == total)
    return counts
}

/** A finite number that is not negative; a string that looks like one is not one. */
private fun JsonElement.number(): Double {
    val raw = this as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val value = raw.doubleOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(value.isFinite() && value >= 0.0)
    return value
}

private fun JsonObject.number(key: String): Double = (this[key] ?: throw NodeFailure(Failure.INVALID_RESPONSE)).number()
private fun JsonObject.optionalNumber(key: String): Double? = if (present(key)) number(key) else null

/** A count: a whole number that is not negative. */
private fun JsonElement.whole(): Long {
    val value = number()
    requireNode(value == Math.floor(value) && value <= MOST_COUNT)
    return value.toLong()
}

private fun JsonObject.whole(key: String): Long = (this[key] ?: throw NodeFailure(Failure.INVALID_RESPONSE)).whole()

/** A count the node could not have reached, and one a double holds exactly. */
private const val MOST_COUNT = 9_007_199_254_740_991.0
