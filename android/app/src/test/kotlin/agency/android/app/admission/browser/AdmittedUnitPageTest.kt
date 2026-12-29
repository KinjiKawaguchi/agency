package agency.android.app.admission.browser

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.app.FakeNode
import agency.android.app.admission.*
import agency.android.app.admission.credentials.*
import agency.android.client.node.*
import agency.android.client.organization.*
import agency.android.client.organization.budget.*
import agency.android.client.organization.convergence.*
import agency.android.client.organization.custody.*
import agency.android.client.organization.kpis.*
import agency.android.client.organization.outcomes.*
import agency.android.client.organization.plugins.*
import agency.android.client.organization.progress.*
import agency.android.client.organization.state.*
import agency.android.client.organization.tasks.*
import agency.android.client.organization.targets.*
import kotlinx.coroutines.flow.MutableStateFlow
import org.junit.Assert.*
import org.junit.Test

/**
 * Every read a unit page asks of its home node goes through the one boundary of the admission it was taken from. A read added to
 * [UnitPageReads] that the admission does not wrap fails here, whichever read it is.
 */
class AdmittedUnitPageTest {
    @Test fun everyReadOfTheCarrierIsAnAdmittedOne() {
        val page = Fixture().active.organizations().unitPage!!
        val members = UnitPageReads::class.java.declaredFields.filter { !it.isSynthetic }
        assertEquals(15, members.size)
        for (member in members) {
            member.isAccessible = true
            val read = member.get(page)
            assertNotNull("${member.name} is not given by the fixture", read)
            assertTrue("${member.name} is ${read.javaClass.name}", read.javaClass.simpleName.startsWith("Admitted"))
        }
    }

    @Test fun aReaderTakenBeforeAReplacementOrADisconnectHandsOutNoCarrier() {
        for (disconnect in listOf(true, false)) {
            val f = Fixture()
            val stale = f.active.organizations()
            if (disconnect) f.lifecycle.forget(f.address) else f.active.restore(f.node())
            assertEquals(Failure.NOT_ADMITTED, assertThrows(NodeFailure::class.java) { stale.unitPage }.reason)
            assertEquals(0, f.calls)
        }
    }

    @Test fun everyReadStopsOnceItsDelegateIsReplacedAndNeverReachesItsSource() {
        val f = Fixture()
        val page = f.active.organizations().unitPage!!
        f.active.restore(f.node())
        for ((name, ask) in asks(page)) assertEquals(name, Failure.NOT_ADMITTED, reasonOf(ask()))
        assertEquals(0, f.calls)
    }

    @Test fun everyReadReachesItsSourceUnderTheSameAdmission() {
        val f = Fixture()
        val page = f.active.organizations().unitPage!!
        val asked = asks(page)
        for ((name, ask) in asked) assertNull(name, reasonOf(ask()))
        assertEquals(asked.size, f.calls)
        assertFalse(f.active.needsSignIn())
    }

    @Test fun everyReadEndsTheAdmissionWhenItsSourceSaysTheSignInEnded() {
        for (index in asks(Fixture().active.organizations().unitPage!!).indices) {
            val f = Fixture(); f.reason = Failure.NOT_ADMITTED
            val (name, ask) = asks(f.active.organizations().unitPage!!)[index]
            assertEquals(name, Failure.NOT_ADMITTED, reasonOf(ask()))
            assertTrue(name, f.active.needsSignIn())
        }
    }

    private fun asks(page: UnitPageReads): List<Pair<String, () -> Any>> = listOf(
        "states.agents" to { page.states.agents("acme", "app") },
        "states.activity" to { page.states.activity("acme", "app", "2026-12-04T10:00:00Z") },
        "states.waiting" to { page.states.waiting("acme", "app") },
        "states.people" to { page.states.people("acme", "app", "alice") },
        "tasks" to { page.tasks!!.read("acme") },
        "progress" to { page.progress!!.read("acme") },
        "budgets.team" to { page.budgets!!.team("acme", "app") },
        "budgets.units" to { page.budgets!!.units("acme") },
        "funding" to { page.funding!!.org("acme") },
        "outcomes" to { page.outcomes!!.org("acme", 90) },
        "outcomeNumbers.history" to { page.outcomeNumbers!!.history("acme", "revenue") },
        "outcomeNumbers.enter" to { page.outcomeNumbers!!.enter("acme", NumberInput("revenue", java.time.LocalDate.of(2026, 12, 4), java.math.BigDecimal("12.5"))) },
        "plugins" to { page.plugins!!.read("acme", "app", "ja") },
        "pluginSpecs" to { page.pluginSpecs!!.read() },
        "pluginWrites.attach" to { page.pluginWrites!!.attach("acme", "app", "maintenance", AttachInput()) },
        "pluginWrites.detach" to { page.pluginWrites!!.detach("acme", "app", "maintenance") },
        "marks" to { page.marks!!.read("acme") },
        "convergence" to { page.convergence!!.read("acme") },
        "targets.read" to { page.targets!!.read("acme", "app") },
        "targets.set" to { page.targets!!.set("acme", "app", "activation", "41.5", "2027-03-31") },
        "targets.clear" to { page.targets!!.clear("acme", "app", "activation") },
        "kpiAdds.held" to { page.kpiAdds!!.held("acme") },
        "kpiAdds.add" to { page.kpiAdds!!.add("acme", NewKpi("Sign-ups", NewKpiUnit.COUNT, true)) },
        "talkCustody.read" to { page.talkCustody!!.read("acme", "app") },
        "talkCustody.set" to { page.talkCustody!!.set("acme", "app", true) })

    private fun reasonOf(answer: Any): Failure? = when (answer) {
        is UnitRead.Failed -> answer.reason
        is TasksRead.Failed -> answer.reason
        is ProgressRead.Failed -> answer.reason
        is BudgetRead.Failed -> answer.reason
        is OutcomesRead.Failed -> answer.reason
        is NumberHistoryRead.Failed -> answer.reason
        is NumberWrite.Failed -> answer.reason
        is PluginsRead.Failed -> answer.reason
        is SpecsRead.Failed -> answer.reason
        is PluginWrite.Failed -> answer.reason
        is MarksRead.Failed -> answer.reason
        is ConvergenceRead.Failed -> answer.reason
        is TargetChangesRead.Failed -> answer.reason
        is OrgChangeWrite.Failed -> answer.reason
        is HeldKpisRead.Failed -> answer.reason
        is TalkCustodyRead.Failed -> answer.reason
        else -> null
    }

    private class Fixture {
        val address = NodeAddress.parse("https://example.test")
        val lifecycle = CredentialLifecycle(MemoryCredentials())
        val active = AdmittedHomeNode(lifecycle.begin(address), lifecycle, "alice")
        var calls = 0
        var reason: Failure? = null
        init { active.install(node(), KeptCredential(address, "alice", "fixture.token")) }
        fun node(): HomeNode = object : HomeNode by FakeNode(), OrganizationHomeNode {
            override val organizationSession = MutableStateFlow<Any>(Any())
            override fun organizations() = object : Organizations {
                override val account = "alice"
                override val isGuest = false
                override val organizations = listOf(OrganizationRef("acme", "Acme"))
                override fun chart(org: String) = ChartRead.Unsupported
                override val unitPage = UnitPageReads(
                    states = object : UnitStates {
                        override fun view(org: String, team: String) = unit(org, team)
                        override fun activity(org: String, team: String, since: String) = unit(org, team)
                    },
                    tasks = UnitTasks { asked(it); reason?.let { TasksRead.Failed(it) } ?: TasksRead.Denied },
                    progress = ProjectProgressReads { asked(it); reason?.let { ProgressRead.Failed(it) } ?: ProgressRead.Denied },
                    budgets = object : BudgetReads {
                        override fun team(org: String, team: String) = budget<TeamBudget>(org, team)
                        override fun units(org: String) = budget<UnitBudgets>(org)
                    },
                    funding = FundingReads { budget<BudgetFunding>(it) },
                    outcomes = OutcomesReads { org, days -> asked(org); assertEquals(90, days); reason?.let { OutcomesRead.Failed(it) } ?: OutcomesRead.Denied },
                    outcomeNumbers = object : OutcomeNumbers {
                        override fun history(org: String, kpi: String): NumberHistoryRead { asked(org); assertEquals("revenue", kpi); return reason?.let { NumberHistoryRead.Failed(it) } ?: NumberHistoryRead.Denied }
                        override fun enter(org: String, input: NumberInput): NumberWrite { asked(org); return reason?.let { NumberWrite.Failed(it) } ?: NumberWrite.NotKnown }
                    },
                    plugins = UnitPlugins { org, unit, lang -> asked(org, unit); assertEquals("ja", lang); reason?.let { PluginsRead.Failed(it) } ?: PluginsRead.Denied },
                    pluginSpecs = UnitPluginSpecs { calls++; reason?.let { SpecsRead.Failed(it) } ?: SpecsRead.Denied },
                    marks = OrgMarks { org -> asked(org); reason?.let { MarksRead.Failed(it) } ?: MarksRead.Denied },
                    convergence = ConvergenceReads { asked(it); reason?.let { ConvergenceRead.Failed(it) } ?: ConvergenceRead.Denied },
                    pluginWrites = object : UnitPluginWrites {
                        override fun attach(org: String, unit: String, plugin: String, input: AttachInput): PluginWrite { asked(org, unit); return written() }
                        override fun detach(org: String, unit: String, plugin: String): PluginWrite { asked(org, unit); return written() }
                        private fun written(): PluginWrite = reason?.let { PluginWrite.Failed(it) } ?: PluginWrite.Done(null)
                    },
                    targets = object : UnitTargetChanges {
                        override fun read(org: String, unit: String): TargetChangesRead { asked(org, unit); return reason?.let { TargetChangesRead.Failed(it) } ?: TargetChangesRead.Denied }
                        override fun set(org: String, unit: String, kpi: String, value: String, by: String): OrgChangeWrite { asked(org, unit); return written() }
                        override fun clear(org: String, unit: String, kpi: String): OrgChangeWrite { asked(org, unit); return written() }
                        private fun written(): OrgChangeWrite = reason?.let { OrgChangeWrite.Failed(it) } ?: OrgChangeWrite.Held("h")
                    },
                    kpiAdds = object : OrgKpiAdds {
                        override fun held(org: String): HeldKpisRead { asked(org); return reason?.let { HeldKpisRead.Failed(it) } ?: HeldKpisRead.Denied }
                        override fun add(org: String, kpi: NewKpi): OrgChangeWrite { asked(org); return reason?.let { OrgChangeWrite.Failed(it) } ?: OrgChangeWrite.Held("h") }
                    },
                    talkCustody = object : TeamTalkCustody {
                        override fun isOffered(org: String) = true
                        override fun read(org: String, team: String): TalkCustodyRead { asked(org, team); return reason?.let { TalkCustodyRead.Failed(it) } ?: TalkCustodyRead.Denied }
                        override fun set(org: String, team: String, letsBrowsers: Boolean): OrgChangeWrite {
                            asked(org, team); return reason?.let { OrgChangeWrite.Failed(it) } ?: OrgChangeWrite.Held("h")
                        }
                    })

                /** A read reaches its source with the org (and team) it was asked for. */
                private fun asked(org: String, team: String? = null) { calls++; assertEquals("acme", org); team?.let { assertEquals("app", it) } }
                private fun unit(org: String, team: String): UnitRead<Nothing> { asked(org, team); return reason?.let { UnitRead.Failed(it) } ?: UnitRead.Denied }
                private fun <T> budget(org: String, team: String? = null): BudgetRead<T> {
                    asked(org, team); return reason?.let { BudgetRead.Failed(it) } ?: BudgetRead.Denied
                }
            }
        }
    }
}
