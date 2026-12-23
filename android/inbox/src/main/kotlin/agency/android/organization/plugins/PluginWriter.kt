package agency.android.organization.plugins

import agency.android.client.node.Failure
import agency.android.client.organization.plugins.*
import java.util.concurrent.atomic.AtomicBoolean

/** What a write of the owner's plugins came to, as the page says it. */
internal sealed interface PluginOutcome {
    data object Done : PluginOutcome
    data object AlreadyAttached : PluginOutcome
    data object Changed : PluginOutcome
    data object NotRead : PluginOutcome
    data object Busy : PluginOutcome
    data class Refused(val status: Int, val reason: String) : PluginOutcome
    data class Failed(val reason: Failure) : PluginOutcome
    data object NotKnown : PluginOutcome
}

/**
 * The writes of one unit's plugins, one at a time (blocking: run it where reads run). A PUT attaches again, so what is not sent goes back to its default; the writer therefore sends
 * only what it has just read: an add is not sent for a plugin that is attached already (by the panels shown, by the panels read again, or by the node's list), and a save is not sent
 * when what the attachment holds is not what the sheet was opened on.
 */
internal class PluginWriter(private val org: String, private val unit: String, private val lang: String,
    private val plugins: UnitPlugins, private val specs: UnitPluginSpecs, private val writes: UnitPluginWrites) {
    private val isWriting = AtomicBoolean(false)

    val offersRuleActions: Boolean get() = writes.offersRuleActions

    fun add(plugin: String, shown: List<PluginPanel>): PluginOutcome = exclusive {
        if (shown.any { isOwn(it, plugin) }) return@exclusive PluginOutcome.AlreadyAttached
        val panels = freshPanels() ?: return@exclusive PluginOutcome.NotRead
        val listed = freshSpecs() ?: return@exclusive PluginOutcome.NotRead
        val isAttached = panels.any { isOwn(it, plugin) } || listed.any { it.id == plugin && UnitRef(org, unit) in it.attachedTo }
        if (isAttached) PluginOutcome.AlreadyAttached else outcomeOf(writes.attach(org, unit, plugin, AttachInput()))
    }

    fun save(plugin: String, draft: SettingsDraft): PluginOutcome = exclusive {
        val panels = freshPanels() ?: return@exclusive PluginOutcome.NotRead
        val held = panels.firstOrNull { isOwn(it, plugin) }?.held
        if (held != draft.held) PluginOutcome.Changed else outcomeOf(writes.attach(org, unit, plugin, draft.input()))
    }

    fun detach(plugin: String): PluginOutcome = exclusive { outcomeOf(writes.detach(org, unit, plugin)) }

    private fun isOwn(panel: PluginPanel, plugin: String) = panel.plugin == plugin && panel.unit == unit

    private fun freshPanels(): List<PluginPanel>? = (plugins.read(org, unit, lang) as? PluginsRead.Ready)?.answer?.panels
    private fun freshSpecs(): List<PluginSpec>? = (specs.read() as? SpecsRead.Ready)?.plugins

    private fun outcomeOf(write: PluginWrite): PluginOutcome = when (write) {
        is PluginWrite.Done -> PluginOutcome.Done
        is PluginWrite.Refused -> PluginOutcome.Refused(write.status, write.reason)
        is PluginWrite.Failed -> PluginOutcome.Failed(write.reason)
        PluginWrite.NotKnown -> PluginOutcome.NotKnown
    }

    private fun exclusive(block: () -> PluginOutcome): PluginOutcome {
        if (!isWriting.compareAndSet(false, true)) return PluginOutcome.Busy
        try { return block() } finally { isWriting.set(false) }
    }
}
