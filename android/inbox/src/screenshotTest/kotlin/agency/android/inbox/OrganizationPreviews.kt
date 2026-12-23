package agency.android.inbox

import agency.android.client.reading.*

import android.content.res.Configuration
import agency.android.client.organization.*
import agency.android.client.node.Failure
import agency.android.organization.*
import agency.android.client.organization.custody.HeldTalkCustody
import agency.android.client.organization.custody.TalkCustodyRead
import agency.android.organization.state.TalkCustodyCard
import agency.android.organization.state.TalkCustodyControls
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import com.android.tools.screenshot.PreviewTest

@Preview(name = "wide-light", widthDp = 720, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "wide-dark", widthDp = 720, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
@Preview(name = "very-wide-light", widthDp = 1400, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "very-wide-dark", widthDp = 1400, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES)
private annotation class OrganizationWidths

private fun treeUnit(id: String, label: String, parent: String? = null) = ChartUnit(id, label, parent, null, null, ChartHolds(0, 0), null, null)
private val treeUnits = listOf(treeUnit("product", "ものづくり"), treeUnit("app", "アプリ", "product"),
    treeUnit("design", "画面の設計", "app"), treeUnit("quality", "動作の確認", "app"),
    treeUnit("writing", "文章と案内", "product"), treeUnit("research", "調査"))
private fun treeChart(org: String, units: List<ChartUnit> = treeUnits) =
    OrganizationChart(org, org, 1, 2, null, null, units, emptyList())
private fun treeBranch(id: String, label: String, read: ChartRead) =
    OrganizationBranch(OrganizationRef(id, label), Reading.Complete(read))
private val organizationReady = Reading.Complete(listOf(
    treeBranch("acme", "Acme", ChartRead.Ready(treeChart("acme"))),
    treeBranch("example", "Example", ChartRead.Ready(treeChart("example", listOf(treeUnit("root", "情報を届ける"), treeUnit("site", "サイト", "root"))))),
))
@Composable private fun ShowOrganization(read: OrganizationTreeRead, at: Int = 0) {
    InboxTheme { OrganizationTreeScreen(read, {}, null, listState = rememberLazyListState(at)) }
}
@PreviewTest @PhonePreviews @OrganizationWidths @Composable fun OrganizationReady() = ShowOrganization(organizationReady)
@PreviewTest @PhonePreviews @Composable fun OrganizationLoading() = ShowOrganization(Reading.Loading)
@PreviewTest @PhonePreviews @Composable fun OrganizationFailed() = ShowOrganization(Reading.Unreadable(listOf(Failure("organization read failed"))))
@PreviewTest @PhonePreviews @Composable fun OrganizationEmpty() = ShowOrganization(Reading.Complete(emptyList()))
@PreviewTest @PhonePreviews @Composable fun OrganizationUnsupported() = ShowOrganization(Reading.Complete(listOf(
    treeBranch("acme", "Acme", ChartRead.Unsupported))))
@PreviewTest @PhonePreviews @Composable fun OrganizationPartial() = ShowOrganization(Reading.Complete(listOf(
    organizationReady.value.first(), treeBranch("example", "Example", ChartRead.Failed(Failure.TRANSPORT)))))
@PreviewTest @Preview(name = "phone-en", widthDp = 390, heightDp = 844, locale = "en")
@Composable fun OrganizationEnglish() = ShowOrganization(Reading.Complete(listOf(
    treeBranch("acme", "Acme", ChartRead.Ready(treeChart("acme", listOf(treeUnit("root", "Product"), treeUnit("app", "App", "root"))))),
)))

private fun custodyControls(read: TalkCustodyRead?, held: HeldTalkCustody? = null) = TalkCustodyControls(read, held, null, false, {}, {})

@Composable private fun ShowTalkCustody(cards: List<Pair<List<String>?, TalkCustodyControls>>) {
    InboxTheme { Surface(Modifier.fillMaxSize()) { Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        cards.forEach { (custody, controls) -> TalkCustodyCard(custody, controls, OrganizationWords.forLanguage("ja")) }
    } } }
}

/** The card as the org says nothing, as browsers are let in, and while a change waits for the root key. */
@PreviewTest @PhonePreviews @Composable fun OrganizationTalkCustody() = ShowTalkCustody(listOf(
    null to custodyControls(TalkCustodyRead.Ready(null)),
    listOf("hardware", "browser") to custodyControls(TalkCustodyRead.Ready(null)),
    listOf("hardware") to custodyControls(TalkCustodyRead.Ready(null), HeldTalkCustody("1", true))))
