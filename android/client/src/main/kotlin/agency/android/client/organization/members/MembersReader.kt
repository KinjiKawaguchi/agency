package agency.android.client.organization.members

import agency.android.client.node.*
import agency.android.client.text.hasHidden
import agency.android.client.text.shownLabel
import java.time.Instant
import kotlinx.serialization.json.*

internal const val MOST_MEMBERS = 1000
internal const val MOST_DEVICES = 100
internal const val MOST_PARTIES = 1000
internal const val MOST_TOPICS = 20
internal const val MOST_ANSWERERS = 10
internal const val MOST_HELD = 200

/** The most code points of a text someone else wrote that is kept: the rest is cut, never drawn. */
internal const val MOST_TEXT = 200

private val ID = Regex("[a-z0-9][a-z0-9-]{0,39}")
private val WIRE_TIME = Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{1,9})?Z")

/**
 * What the node says of one org's people. Only the fields listed are read (an extra one is never kept); the org is the one asked; every list is a list within its bound; an id is of the
 * form an id has; a name or a topic someone wrote is made printable and cut; a role and a key kind are ones this client knows; a time is a time. Any other answer is refused whole, so that
 * a screen never draws a person it cannot name or a date it cannot read.
 */
internal fun readPeople(body: String, org: String): OrgPeople {
    val raw = decode<JsonObject>(body)
    requireNode(raw.text("org") == org)
    val members = raw.list("members", MOST_MEMBERS).map(::member)
    requireNode(members.map { it.id }.distinct().size == members.size)
    val seats = raw.list("seats", MOST_PARTIES).map(::party)
    val externals = raw.list("externals", MOST_PARTIES).map(::party)
    requireNode(seats.map { it.id }.distinct().size == seats.size)
    requireNode(externals.map { it.id }.distinct().size == externals.size)
    val held = if (raw.present("held")) raw.list("held", MOST_HELD).map { held(it, org) } else emptyList()
    requireNode(held.map { it.id }.distinct().size == held.size)
    return OrgPeople(org, members, seats, externals, held)
}

/** A held change of the org asked: its id, kind and member are checked and its words are made printable and cut; it names no key. */
private fun held(element: JsonElement, org: String): HeldChange {
    val raw = element.obj()
    requireNode(raw.text("org") == org)
    requireNode(raw.text("kind").length <= MOST_TEXT)
    raw.id("member")
    val id = raw.text("id")
    requireNode(id.length <= MOST_TEXT && !hasHidden(id))
    return HeldChange(id, raw.label("what"), raw.time("receivedAt"))
}

private fun member(element: JsonElement): OrgMember {
    val raw = element.obj()
    val role = when (raw.text("role")) { "member" -> MemberRole.MEMBER; "answerer" -> MemberRole.ANSWERER; else -> throw NodeFailure(Failure.INVALID_RESPONSE) }
    val devices = raw.list("devices", MOST_DEVICES).map(::device)
    requireNode(devices.map { it.id }.distinct().size == devices.size)
    return OrgMember(raw.id("id"), raw.label("label"), role, raw.optionalId("department"), raw.flag("isHosted"), raw.optionalFlag("hasSignIn"), devices)
}

private fun device(element: JsonElement): MemberDevice {
    val raw = element.obj()
    val kind = when (raw.text("keyKind")) { "ed25519" -> KeyKind.ED25519; "p256" -> KeyKind.P256; else -> throw NodeFailure(Failure.INVALID_RESPONSE) }
    return MemberDevice(raw.id("id"), raw.label("label"), kind, raw.time("addedAt"))
}

private fun party(element: JsonElement): OrgParty {
    val raw = element.obj()
    val topics = raw.list("askAbout", MOST_TOPICS).map { shown(it.string()) }
    val answerers = raw.list("answeredBy", MOST_ANSWERERS).map { idOf(it.string()) }
    return OrgParty(raw.id("id"), raw.label("label"), raw.optionalId("department"), topics, answerers)
}

private fun JsonElement.obj() = this as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.list(key: String, most: Int): JsonArray {
    val list = this[key] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(list.size <= most)
    return list
}
private fun JsonElement.string(): String {
    val raw = this as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(raw.isString && raw.content.isNotEmpty())
    return raw.content
}
private fun JsonObject.text(key: String): String = (this[key] ?: throw NodeFailure(Failure.INVALID_RESPONSE)).string()
private fun idOf(value: String): String = value.also { requireNode(it.matches(ID)) }
private fun JsonObject.id(key: String): String = idOf(text(key))
private fun JsonObject.optionalId(key: String): String? = if (present(key)) id(key) else null
private fun JsonObject.present(key: String): Boolean = this[key].let { it != null && it !is JsonNull }

/** A text someone else wrote, made printable and cut to its bound; what is left of it is not empty. */
private fun shown(raw: String): String = shownLabel(raw).let { text ->
    val cut = if (text.codePointCount(0, text.length) > MOST_TEXT) text.substring(0, text.offsetByCodePoints(0, MOST_TEXT)) else text
    cut.also { requireNode(it.isNotBlank()) }
}
private fun JsonObject.label(key: String): String = shown(text(key))
private fun JsonObject.flag(key: String): Boolean {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    return raw.booleanOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
}
private fun JsonObject.optionalFlag(key: String): Boolean? = if (present(key)) flag(key) else null
private fun JsonObject.time(key: String): Instant {
    val value = text(key)
    requireNode(value.matches(WIRE_TIME))
    return try { Instant.parse(value) } catch (_: java.time.format.DateTimeParseException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
}
