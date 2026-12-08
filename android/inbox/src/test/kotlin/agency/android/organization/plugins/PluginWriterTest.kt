package agency.android.organization.plugins

import agency.android.client.node.Failure
import agency.android.client.organization.plugins.*
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.*
import org.junit.Test

/**
 * A PUT attaches again, so what is not sent goes back to its default: the writer sends only what it has just read. An add is not sent for a plugin that is attached already,
 * and a save is not sent when what the attachment holds is not what the sheet was opened on.
 */
class PluginWriterTest {
    private val held = HeldAttachment(3600, listOf("mark", "notify"), listOf(PluginLimit("alerts", "0")), buildJsonObject { put("window", 7); put("host", "git.example") })

    private fun panel(plugin: String = "p", unit: String = "app", held: HeldAttachment? = this.held) =
        PluginPanel(plugin, "Maintenance", "alerts", unit, 3600, PanelState.OK, emptyList(), emptyList(), if (unit == "app") held else null)

    private fun spec(id: String = "p", attachedTo: List<UnitRef> = emptyList()) = PluginSpec(id, "Maintenance", "alerts", true, attachedTo)

    private class Node {
        var specs: SpecsRead = SpecsRead.Ready(emptyList())
        var read: PluginsRead = PluginsRead.Ready(UnitPanels("acme", "app", emptyList()))
        var write: PluginWrite = PluginWrite.Done(Attached("p", 3600))
        val sent = java.util.Collections.synchronizedList(mutableListOf<String>())
        val bodies = java.util.Collections.synchronizedList(mutableListOf<AttachInput>())
        var inWrite: () -> Unit = {}
        val reads = java.util.concurrent.atomic.AtomicInteger()
        val plugins = UnitPlugins { _, _, _ -> reads.incrementAndGet(); read }
        val specSource = UnitPluginSpecs { specs }
        val writes = object : UnitPluginWrites {
            override fun attach(org: String, unit: String, plugin: String, input: AttachInput): PluginWrite { sent += "PUT $org/$unit/$plugin"; bodies += input; inWrite(); return write }
            override fun detach(org: String, unit: String, plugin: String): PluginWrite { sent += "DELETE $org/$unit/$plugin"; inWrite(); return write }
        }
        fun writer() = PluginWriter("acme", "app", "ja", plugins, specSource, writes)
    }
    private fun ready(vararg panels: PluginPanel) = PluginsRead.Ready(UnitPanels("acme", "app", panels.toList()))

    @Test fun anAddIsNotSentForAPluginTheShownPanelsHave() {
        val node = Node()
        assertEquals(PluginOutcome.AlreadyAttached, node.writer().add("p", listOf(panel())))
        assertTrue(node.sent.isEmpty() && node.reads.get() == 0)
    }

    @Test fun anAddIsNotSentForAPluginThePanelsReadJustNowHaveOrTheNodesListSaysIsAttachedToThisUnit() {
        val byPanels = Node(); byPanels.read = ready(panel())
        assertEquals(PluginOutcome.AlreadyAttached, byPanels.writer().add("p", emptyList()))
        val byList = Node(); byList.specs = SpecsRead.Ready(listOf(spec(attachedTo = listOf(UnitRef("other", "app"), UnitRef("acme", "app")))))
        assertEquals(PluginOutcome.AlreadyAttached, byList.writer().add("p", emptyList()))
        assertTrue(byPanels.sent.isEmpty() && byList.sent.isEmpty())
    }

    @Test fun aPanelOrAnAttachmentOfAnotherUnitOrPluginDoesNotStopTheAdd() {
        val node = Node()
        node.read = ready(panel(plugin = "q"), panel(plugin = "p", unit = "product"))
        node.specs = SpecsRead.Ready(listOf(spec(attachedTo = listOf(UnitRef("acme", "site"), UnitRef("other", "app"))), spec("q", attachedTo = listOf(UnitRef("acme", "app")))))
        assertEquals(PluginOutcome.Done, node.writer().add("p", listOf(panel(plugin = "q"))))
        assertEquals(listOf("PUT acme/app/p"), node.sent)
    }

    @Test fun anAddSendsTheDefaultsOnly() {
        val node = Node()
        node.writer().add("p", emptyList())
        assertEquals(listOf(AttachInput()), node.bodies)
        assertEquals(AttachInput(null, null, null, null), node.bodies.single())
    }

    @Test fun anAddIsNotSentWhenTheUnitsPluginsOrTheNodesListCannotBeReadJustNow() {
        for ((read, specs) in listOf(
            PluginsRead.Denied to SpecsRead.Ready(emptyList()), PluginsRead.Failed(Failure.TRANSPORT) to SpecsRead.Ready(emptyList()),
            ready() to SpecsRead.Denied, ready() to SpecsRead.Failed(Failure.TRANSPORT))) {
            val node = Node(); node.read = read; node.specs = specs
            assertEquals(PluginOutcome.NotRead, node.writer().add("p", emptyList()))
            assertTrue(node.sent.isEmpty())
        }
    }

    @Test fun aSecondPressWhileAWriteIsUnderWayIsNotSent() {
        val node = Node()
        val inWrite = CountDownLatch(1); val release = CountDownLatch(1)
        node.inWrite = { inWrite.countDown(); check(release.await(5, TimeUnit.SECONDS)) }
        val writer = node.writer()
        val first = Thread { writer.add("p", emptyList()) }
        first.start()
        assertTrue(inWrite.await(5, TimeUnit.SECONDS))
        assertEquals(PluginOutcome.Busy, writer.add("p", emptyList()))
        assertEquals(PluginOutcome.Busy, writer.detach("p"))
        assertEquals(PluginOutcome.Busy, writer.save("p", SettingsDraft(held)))
        release.countDown(); first.join()
        assertEquals(listOf("PUT acme/app/p"), node.sent)
    }

    @Test fun aRetryAfterAnAnswerThatDidNotComeIsNotSentWhenTheAddTookEffect() {
        val node = Node(); node.write = PluginWrite.NotKnown
        assertEquals(PluginOutcome.NotKnown, node.writer().add("p", emptyList()))
        node.read = ready(panel())
        node.specs = SpecsRead.Ready(listOf(spec(attachedTo = listOf(UnitRef("acme", "app")))))
        assertEquals(PluginOutcome.AlreadyAttached, node.writer().add("p", emptyList()))
        assertEquals(1, node.sent.size)
        val didNot = Node(); didNot.write = PluginWrite.Failed(Failure.TRANSPORT)
        assertEquals(PluginOutcome.Failed(Failure.TRANSPORT), didNot.writer().add("p", emptyList()))
        didNot.write = PluginWrite.Done(Attached("p", 3600))
        assertEquals(PluginOutcome.Done, didNot.writer().add("p", emptyList()))
        assertEquals(2, didNot.sent.size)
    }

    @Test fun aSaveIsNotSentWhenAnyThingTheAttachmentHoldsIsNotWhatTheSheetWasOpenedOn() {
        val changed = listOf(
            held.copy(everySeconds = 7200), held.copy(onBroken = listOf("mark")), held.copy(onBroken = listOf("notify", "mark")), held.copy(limits = emptyList()),
            held.copy(limits = listOf(PluginLimit("alerts", "1"))), held.copy(settings = buildJsonObject { put("window", 8); put("host", "git.example") }), held.copy(settings = JsonObject(emptyMap())),
            held.copy(settings = buildJsonObject { put("window", 7); put("host", "git.example"); put("extra", JsonPrimitive(1)) }))
        for (now in changed) {
            val node = Node(); node.read = ready(panel(held = now))
            assertEquals(now.toString(), PluginOutcome.Changed, node.writer().save("p", SettingsDraft(held, 86_400, false)))
            assertTrue(node.sent.isEmpty())
        }
    }

    @Test fun aSaveIsNotSentWhenThePanelIsGoneOrHasNothingToSaveOverOrCannotBeRead() {
        val gone = Node(); gone.read = ready()
        assertEquals(PluginOutcome.Changed, gone.writer().save("p", SettingsDraft(held)))
        val above = Node(); above.read = ready(panel(unit = "product"))
        assertEquals(PluginOutcome.Changed, above.writer().save("p", SettingsDraft(held)))
        val bare = Node(); bare.read = ready(panel(held = null))
        assertEquals(PluginOutcome.Changed, bare.writer().save("p", SettingsDraft(held)))
        val unread = Node(); unread.read = PluginsRead.Failed(Failure.TRANSPORT)
        assertEquals(PluginOutcome.NotRead, unread.writer().save("p", SettingsDraft(held)))
        assertTrue(gone.sent.isEmpty() && above.sent.isEmpty() && bare.sent.isEmpty() && unread.sent.isEmpty())
    }

    @Test fun aSaveSendsWhatTheAttachmentHeldWithOnlyTheTwoSettingsChanged() {
        val node = Node(); node.read = ready(panel())
        assertEquals(PluginOutcome.Done, node.writer().save("p", SettingsDraft(held, 86_400, false)))
        assertEquals(listOf("PUT acme/app/p"), node.sent)
        assertEquals(AttachInput(86_400, listOf("notify"), held.limits, held.settings), node.bodies.single())
    }

    @Test fun aSaveSendsTheOwnersOwnLimitsAndNeverTheLimitInForceOfARule() {
        val own = held.copy(limits = listOf(PluginLimit("alerts", "7")))
        val withRule = PluginPanel("p", "Maintenance", "alerts", "app", 3600, PanelState.OK, emptyList(),
            listOf(PanelRule("alerts", "No alert", RuleState.KEPT, RuleUnit.COUNT, "3", "0")), own)
        val node = Node(); node.read = ready(withRule)
        assertEquals(PluginOutcome.Done, node.writer().save("p", SettingsDraft(own, 86_400, true)))
        assertEquals(listOf(PluginLimit("alerts", "7")), node.bodies.single().limits)
    }

    @Test fun aDetachIsOneDeleteAndNothingElse() {
        val node = Node(); node.write = PluginWrite.Done(null)
        assertEquals(PluginOutcome.Done, node.writer().detach("p"))
        assertEquals(listOf("DELETE acme/app/p"), node.sent)
        assertEquals(0, node.reads.get())
    }

    @Test fun whatTheNodeAnswersIsWhatTheOutcomeSays() {
        for ((write, outcome) in listOf(PluginWrite.Refused(409, "full") to PluginOutcome.Refused(409, "full"), PluginWrite.NotKnown to PluginOutcome.NotKnown,
            PluginWrite.Failed(Failure.NOT_ADMITTED) to PluginOutcome.Failed(Failure.NOT_ADMITTED), PluginWrite.Done(null) to PluginOutcome.Done)) {
            val node = Node(); node.write = write
            assertEquals(outcome, node.writer().detach("p"))
        }
    }
}
