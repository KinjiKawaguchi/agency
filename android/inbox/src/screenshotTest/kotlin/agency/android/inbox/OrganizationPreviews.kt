package agency.android.inbox

import android.content.res.Configuration
import agency.android.client.organization.*
import agency.android.client.node.Failure
import agency.android.organization.*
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
    OrganizationBranch(OrganizationRef(id, label), OrganizationBranchRead.Answer(read))
private val organizationReady = OrganizationTreeRead.Ready(listOf(
    treeBranch("acme", "Acme", ChartRead.Ready(treeChart("acme"))),
    treeBranch("example", "Example", ChartRead.Ready(treeChart("example", listOf(treeUnit("root", "情報を届ける"), treeUnit("site", "サイト", "root"))))),
))
@Composable private fun ShowOrganization(read: OrganizationTreeRead, at: Int = 0) {
    InboxTheme { OrganizationTreeScreen(read, {}, { _, _ -> }, listState = rememberLazyListState(at)) }
}
@PreviewTest @PhonePreviews @OrganizationWidths @Composable fun OrganizationReady() = ShowOrganization(organizationReady)
@PreviewTest @PhonePreviews @Composable fun OrganizationLoading() = ShowOrganization(OrganizationTreeRead.Loading)
@PreviewTest @PhonePreviews @Composable fun OrganizationFailed() = ShowOrganization(OrganizationTreeRead.Failed)
@PreviewTest @PhonePreviews @Composable fun OrganizationEmpty() = ShowOrganization(OrganizationTreeRead.Ready(emptyList()))
@PreviewTest @PhonePreviews @Composable fun OrganizationUnsupported() = ShowOrganization(OrganizationTreeRead.Ready(listOf(
    treeBranch("acme", "Acme", ChartRead.Unsupported))))
@PreviewTest @PhonePreviews @Composable fun OrganizationPartial() = ShowOrganization(OrganizationTreeRead.Ready(listOf(
    organizationReady.branches.first(), treeBranch("example", "Example", ChartRead.Failed(Failure.TRANSPORT)))))
@PreviewTest @Preview(name = "phone-en", widthDp = 390, heightDp = 844, locale = "en")
@Composable fun OrganizationEnglish() = ShowOrganization(OrganizationTreeRead.Ready(listOf(
    treeBranch("acme", "Acme", ChartRead.Ready(treeChart("acme", listOf(treeUnit("root", "Product"), treeUnit("app", "App", "root"))))),
)))
