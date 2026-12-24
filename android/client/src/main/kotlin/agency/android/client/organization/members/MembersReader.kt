package agency.android.client.organization.members

import agency.android.client.held.HeldFields
import agency.android.client.node.*
import agency.android.client.text.hasHidden
import kotlinx.serialization.json.*

internal const val MOST_MEMBERS = 1000
internal const val MOST_DEVICES = 100
internal const val MOST_PARTIES = 1000
internal const val MOST_TOPICS = 20
internal const val MOST_ANSWERERS = 10
internal const val MOST_HELD = 200

/** The most code points of a text someone else wrote that is kept: the rest is cut, never drawn. */
internal const val MOST_TEXT = 200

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
    val nodes = if (raw.present("nodes")) raw.list("nodes", MOST_MEMBERS).map(::hostingAccount) else emptyList()
    requireNode(nodes.map { it.id }.distinct().size == nodes.size)
    val canInvite = raw.present("canInvite") && raw.boolean("canInvite")
    return OrgPeople(org, members, seats, externals, held, nodes, canInvite = canInvite)
}

private fun hostingAccount(element: JsonElement): MemberNode {
    val raw = element.obj()
    return MemberNode(raw.id("id"), raw.label("label"))
}

/** A held change of the org asked: its id, kind and member are checked and its words are made printable and cut; it names no key. */
private fun held(element: JsonElement, org: String): HeldChange {
    val raw = element.obj()
    requireNode(raw.text("org") == org)
    requireNode(raw.text("kind").length <= MOST_TEXT)
    raw.id("member")
    val id = raw.text("id")
    requireNode(id.length <= MOST_TEXT && !hasHidden(id))
    val what = raw.label("what")
    return HeldChange(id, what, raw.time("receivedAt"), heldFields(raw, org, what))
}

/**
 * The fields a screen words a held change from: each is read leniently, so a field in a form this client does not read is left out (and the change is then said in the node's own words)
 * and takes neither the change nor the list away. The kind is not checked against a list: a kind this client does not know is said as the node says it.
 */
private fun heldFields(raw: JsonObject, org: String, what: String): HeldFields {
    fun text(key: String): String? = (raw[key] as? JsonPrimitive)?.takeIf { it.isString && it.content.isNotEmpty() }?.content?.let { printable(it, MOST_TEXT) }
    fun texts(key: String): List<String>? {
        val list = raw[key] as? JsonArray ?: return null
        val read = list.map { (it as? JsonPrimitive)?.takeIf { one -> one.isString && one.content.isNotEmpty() }?.content?.let { line -> printable(line, MOST_TEXT) } }
        return if (read.isEmpty() || read.any { it == null }) null else read.filterNotNull()
    }
    val budget = (raw["weeklyBudgetUsd"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull?.takeIf { it >= 0 }
    return HeldFields(
        text("kind"), org, what, text("member"), text("label"), text("device"), text("team"), text("epic"), text("kpi"), text("replaces"), text("unit"), text("value"), text("by"),
        budget, texts("custody"), texts("changes"),
    )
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
    val answerers = raw.list("answeredBy", MOST_ANSWERERS).map { nodeId(it.string()) }
    return OrgParty(raw.id("id"), raw.label("label"), raw.optionalId("department"), topics, answerers, raw.optionalId("unit"))
}

private fun JsonObject.optionalId(key: String): String? = if (present(key)) id(key) else null

private fun shown(raw: String): String = printable(raw, MOST_TEXT)
private fun JsonObject.label(key: String): String = label(key, MOST_TEXT)
private fun JsonObject.flag(key: String): Boolean = boolean(key)
private fun JsonObject.optionalFlag(key: String): Boolean? = if (present(key)) flag(key) else null
