package agency.android.client.held

import agency.android.client.text.shownLabel

/**
 * The fields a held change (a change others asked the root key to sign) is worded from, as the node wrote them. Every field but the kind and the node's own words may be missing, and a
 * kind or a field this client does not know is not an error: the change is then said in the node's own words.
 */
data class HeldFields(
    val kind: String?, val org: String, val what: String?, val member: String? = null, val label: String? = null, val device: String? = null,
    val team: String? = null, val epic: String? = null, val kpi: String? = null, val replaces: String? = null, val unit: String? = null,
    val value: String? = null, val by: String? = null, val weeklyBudgetUsd: Long? = null, val custody: List<String>? = null, val changes: List<String>? = null,
    val keyCustody: String? = null, val key: String? = null, val keyCode: String? = null,
    val newKpi: HeldNewKpi? = null,
)

/** The KPI an `addKpi` asks for, as the node wrote it: its name, and, for the sentence, what it is measured in and which way is better. */
data class HeldNewKpi(val label: String, val unit: String? = null, val currency: String? = null, val goodWhen: String? = null)

/** The words of a screen for a held change: [has] tells whether the language words a kind (English shows the node's own English for the kinds beyond the first four). */
interface HeldWords {
    fun has(key: String): Boolean
    fun text(key: String, vararg values: Pair<String, Any>): String
}

/**
 * What a held change does, in the screen's words from its kind and fields; the node's own words for a kind that is not known, for a language that does not word it, and for a change that
 * has lost a field its sentence needs, and a plain empty text when it has neither. A name (a unit, a team, a KPI) is said as the org gives it, or by its id; a project and a label are
 * somebody's text, made printable. The present value of a target or a budget is said only when the org holds it. `names` is none while the org's names are still being read for the first
 * time: a change that is worded from them then keeps the node's own words, and is not said with ids that a moment later become names.
 */
fun describeHeldChange(change: HeldFields, names: HeldNames?, words: HeldWords): String {
    val said = held(change, names, words)
    return said ?: shownLabel(change.what.orEmpty())
}

/** The kinds of held change an owner's device may approve (the node's table has a row for each); a version an agent signed with a unit's key (`unitChange`) is never approved from a device. */
val APPROVABLE_KINDS: Set<String> = setOf(
    "addMember", "addDevice", "removeDevice", "renameDevice", "claimSeat", "setAim", "clearAim", "setTarget", "clearTarget",
    "setUnitBudget", "clearUnitBudget", "setTalkCustody",
)

/**
 * Whether the screen of a held change offers its approval: the kind is one the owner's device approves and the app words the change from the fields the list has. The key a change adds and
 * where it is kept are not in the list, so they are required where they are shown, in the confirmation made from the terms ([approvalSentence]), which refuses what it cannot say.
 */
fun canApprove(change: HeldFields, names: HeldNames?, words: HeldWords): Boolean =
    change.kind in APPROVABLE_KINDS && held(change, names, words) != null

/**
 * What an approval of a held change shows: the change's own sentence in the screen's words, from its kind and fields, and none for a kind the owner's device does not approve, for a kind or a
 * language the app does not word, and for a change that lacks a field its sentence needs. The node's own words are never used here: the approval binds the fields, and a sentence the app did not
 * make from them is not what is approved. A change that puts a key in the org says which key (its pairing code, to compare with the device's own screen) and where that key is kept, as the
 * device that added it said, each on a line of its own, because the approval binds both: a key the app has no code for and a custody it has no name for are not approved.
 */
fun approvalSentence(change: HeldFields, names: HeldNames?, words: HeldWords): String? {
    if (change.kind !in APPROVABLE_KINDS) return null
    val sentence = held(change, names, words) ?: return null
    val code = keyLine(change, words) ?: return null
    val custody = custodyLine(change, words) ?: return null
    return (listOf(sentence) + code + custody).joinToString("\n")
}

/** The kinds that put a key in the org: their approval binds it, so it is always said. */
private val KEY_KINDS = setOf("addMember", "addDevice", "claimSeat")

/** The line of the key's pairing code (none, as an empty list, for a kind with no key), or null when the key is there and cannot be said. */
private fun keyLine(change: HeldFields, words: HeldWords): List<String>? {
    if (change.kind !in KEY_KINDS && change.key == null) return emptyList()
    val code = change.keyCode?.takeIf { change.key != null && it.isNotBlank() } ?: return null
    return if (words.has("root.keyCode")) listOf(words.text("root.keyCode", "code" to shownLabel(code))) else null
}

/** The line of where the key is kept (none, as an empty list, when the device said nothing), or null when it is a custody the app has no name for. */
private fun custodyLine(change: HeldFields, words: HeldWords): List<String>? {
    val custody = change.keyCustody ?: return emptyList()
    val name = "root.custody.$custody".takeIf(words::has) ?: return null
    return if (words.has("root.keyCustody")) listOf(words.text("root.keyCustody", "custody" to words.text(name))) else null
}

/** The units a KPI counts in other than money, as the node names them. */
private val PLAIN_UNITS = setOf("percent", "count", "ratio", "seconds")

/** The sentence of a new KPI, or none where its unit or direction is not one the app has a word for. Money is said by its currency code, US dollars by name. */
private fun newKpiSentence(kpi: HeldNewKpi, words: HeldWords): String? {
    val unit = if (kpi.unit == "money") kpi.currency?.let { if (it == "USD") words.text("root.kpiUnit.usd") else shownLabel(it) }
    else kpi.unit?.takeIf { it in PLAIN_UNITS }?.let { words.text("root.kpiUnit.$it") }
    val better = "root.kpiBetter.${kpi.goodWhen}".takeIf(words::has)?.let { words.text(it) }
    return if (unit == null || better == null) null else words.text("root.addKpi", "kpi" to shownLabel(kpi.label), "unit" to unit, "better" to better)
}

private fun held(change: HeldFields, read: HeldNames?, words: HeldWords): String? {
    val kind = change.kind ?: return null
    // A talk custody change has two sentences, by whether the browser is in the list; the kind itself has no key.
    if (!words.has(if (kind == "setTalkCustody") "root.talkWithBrowsers" else "root.$kind")) return null
    val names = read ?: if (HeldNames.needsNames(kind)) return null else HeldNames.NONE
    val org = change.org
    fun shown(text: String?) = text?.let(::shownLabel)
    val member = shown(change.member)
    val label = shown(change.label)
    val team = change.team?.let { shownLabel(names.team(org, it) ?: it) }
    val unit = change.unit?.let { shownLabel(names.unit(org, it) ?: it) }
    fun kpi(id: String) = shownLabel(names.kpi(org, id) ?: id)
    val key = "root.$kind"
    return when (kind) {
        "addMember", "addDevice" -> if (member != null && label != null) words.text(key, "label" to label, "member" to member) else null
        "removeDevice" -> {
            val device = shown(change.device)
            if (member != null && device != null) words.text(key, "device" to device, "member" to member) else null
        }
        "renameDevice" -> {
            val device = shown(change.device)
            if (member != null && device != null && label != null) words.text(key, "device" to device, "label" to label, "member" to member) else null
        }
        "addKpi" -> change.newKpi?.let { newKpiSentence(it, words) }
        "claimSeat" -> if (member != null && label != null) words.text(key, "seat" to member, "label" to label) else null
        "setAim" -> {
            val epic = shown(change.epic)
            val to = change.kpi
            val from = change.replaces
            when {
                team == null || epic == null || to == null -> null
                from == null -> words.text(key, "team" to team, "epic" to epic, "kpi" to kpi(to))
                else -> words.text("root.changeAim", "team" to team, "epic" to epic, "from" to kpi(from), "to" to kpi(to))
            }
        }
        "clearAim" -> {
            val epic = shown(change.epic)
            val id = change.kpi
            if (team != null && epic != null && id != null) words.text(key, "team" to team, "epic" to epic, "kpi" to kpi(id)) else null
        }
        "setTarget" -> {
            val id = change.kpi
            val unitId = change.unit
            val value = shown(change.value)
            val by = shown(change.by)
            if (unit == null || unitId == null || id == null || value == null || by == null) null
            else names.target(org, unitId, id)?.let { current ->
                words.text("root.changeTarget", "unit" to unit, "kpi" to kpi(id), "currentValue" to shownLabel(current.value), "currentBy" to shownLabel(current.by), "value" to value, "by" to by)
            } ?: words.text(key, "unit" to unit, "kpi" to kpi(id), "value" to value, "by" to by)
        }
        "clearTarget" -> change.kpi?.let { id -> if (unit != null) words.text(key, "unit" to unit, "kpi" to kpi(id)) else null }
        "setUnitBudget" -> {
            val usd = change.weeklyBudgetUsd
            val unitId = change.unit
            if (unit == null || unitId == null || usd == null) null
            else names.budget(org, unitId)?.let { before -> words.text("root.changeUnitBudget", "unit" to unit, "from" to before, "to" to usd) }
                ?: words.text(key, "unit" to unit, "usd" to usd)
        }
        // The wire does not carry the amount that is taken away: it is said from what the org holds, and the node's words stand where that cannot be read.
        "clearUnitBudget" -> change.unit?.let { id -> names.budget(org, id)?.let { usd -> if (unit != null) words.text(key, "unit" to unit, "usd" to usd) else null } }
        "setTalkCustody" -> {
            val custody = change.custody
            when {
                team == null || custody == null -> null
                "browser" in custody -> words.text("root.talkWithBrowsers", "team" to team)
                "hardware" in custody -> words.text("root.talkWithHardwareOnly", "team" to team)
                else -> null
            }
        }
        "unitChange" -> {
            val lines = change.changes
            if (member != null && unit != null && lines != null) words.text(key, "agent" to member, "unit" to unit, "changes" to lines.joinToString("; ") { shownLabel(it) }) else null
        }
        else -> null
    }
}
