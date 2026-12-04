package agency.android.client.organization.budget

import agency.android.client.inbox.*
import agency.android.client.node.*

internal const val amount = """{"spentUsd":12.5,"capUsd":50,"state":"ok"}"""
internal const val unitRow = """{"unit":"root","spentUsd":12.5,"capUsd":50,"state":"ok","givenUsd":60,"exceeded":true,"partial":true}"""
internal fun unitsBody(rows: String = unitRow) = """{"org":"acme","weekStart":"2026-11-23","generatedAt":"2026-11-23T00:00:00Z","total":$amount,"units":[$rows]}"""
internal fun teamBody(team: String = amount) = """{"weekStart":"2026-11-23","team":$team,"org":$amount}"""
internal const val usage = """{"name":"sevenDay","lengthHours":168,"utilization":91,"resetsAt":"2026-11-30T00:00:00Z"}"""
internal fun source(windows: String = usage) = """{"id":"one","label":"Source","kind":"subscription","windows":[$windows],"sameAs":[]}"""
internal fun fundingBody(sources: String = source()) = """{"funding":{"nodes":[{"node":{"origin":"https://home.example.test","label":"Home"},"isHome":true,"state":"read","sources":[$sources]}]},"thresholds":[{"source":"one","sevenDayThreshold":90}]}"""
internal class BudgetFixture(guest: Boolean = false, capabilities: Set<String> = setOf("budget", "unitBudgets", "orgProgress")) {
    val paths = mutableListOf<String>()
    var status = 200
    var body: String? = null
    var offline = false
    val reader = UnitBudgetClient(capabilities,
        Me(Account("owner", "Owner"), listOf(Org("acme", "Acme", emptyList()), Org("other", "Other", emptyList())), emptyList(), guest)) { path ->
        paths.add(path)
        if (offline) throw NodeFailure(Failure.TRANSPORT)
        val answer = body ?: when {
            "/teams/" in path -> teamBody()
            "/progress" in path -> fundingBody()
            else -> unitsBody().replace("acme", path.split('/')[3])
        }
        NodeResponse(status, answer)
    }
    fun all(org: String = "acme") = listOf(reader.units(org), reader.team(org, "app"), reader.funding(org))
}
