package agency.android.inbox

import agency.android.client.inbox.explanation.CellTone
import agency.android.client.inbox.explanation.Part
import agency.android.client.inbox.explanation.Tone
import agency.android.client.organization.*
import agency.android.client.organization.plugins.*
import agency.android.client.reading.Reading
import agency.android.organization.OrganizationWords
import agency.android.organization.plugins.PluginPanels
import agency.android.organization.plugins.PluginSettingsForm
import agency.android.organization.plugins.SettingsDraft
import agency.android.organization.plugins.limitFields
import agency.android.organization.plugins.typedLimit
import android.content.res.Configuration
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.android.tools.screenshot.PreviewTest
import kotlinx.serialization.json.JsonObject

private fun unit(id: String, label: String, parent: String? = null) = ChartUnit(id, label, parent, null, null, ChartHolds(0, 0), null, null, emptyList())

// Demo names only: the 開発 unit under プロダクト, a maintenance plugin attached to 開発 and one attached to プロダクト.
private val pluginChart = OrganizationChart("acme", "Acme", 1, 2, null, null, listOf(unit("product", "プロダクト"), unit("dev", "開発", "product")), emptyList(), emptyList())

private val repositories = Part.Table("リポジトリ", listOf("リポジトリ", "脆弱性の警告", "最後の更新"),
    listOf(listOf("web", "0", "2 日前"), listOf("node", "3", "9 日前"), listOf("docs", "0", "1 日前")), null,
    listOf(CellTone(0, 1, Tone.GOOD), CellTone(1, 1, Tone.WARN), CellTone(1, 2, Tone.WARN), CellTone(2, 1, Tone.GOOD)))

private val maintenance = PluginPanel("maintenance", "保守の状態", "リポジトリの警告と更新", "dev", 3600, PanelState.OK,
    listOf(repositories, Part.Text(null, "node の警告が 3 件、9 日前から残っています。", Tone.WARN)),
    listOf(PanelRule("alerts", "警告が 0 件", RuleState.BROKEN), PanelRule("fresh", "7 日以内に更新", RuleState.BROKEN)))

private val above = PluginPanel("cost", "開発の数字", "マージ、出荷までの時間、費用", "product", 86_400, PanelState.OK,
    listOf(Part.Text(null, "今週のマージは 18 件、出荷までの中央値は 1.4 日です。", Tone.GOOD)), emptyList())

private val unreadable = PluginPanel("licences", "ライセンス", "依存のライセンス", "dev", 7_200, PanelState.UNREADABLE, emptyList(), emptyList())

@Composable private fun ShowPanels(vararg panels: PluginPanel) = InboxTheme {
    androidx.compose.foundation.layout.Column(Modifier.padding(24.dp)) {
        PluginPanels(pluginChart, "dev", Reading.Complete(PluginsRead.Ready(UnitPanels("acme", "dev", panels.toList()))), OrganizationWords.forLanguage("ja"))
    }
}

@PreviewTest @PhonePreviews @Composable fun PluginPanelWithATable() = ShowPanels(maintenance)
@PreviewTest @PhonePreviews @Composable fun PluginPanelAttachedAbove() = ShowPanels(maintenance, above)
@PreviewTest @PhonePreviews @Composable fun PluginPanelThatCannotBeRead() = ShowPanels(unreadable)

private val heldSettings = HeldAttachment(3600, listOf("mark", "request"), listOf(PluginLimit("alerts", "0")), JsonObject(emptyMap()))

private val limitedRules = listOf(PanelRule("alerts", "重大・高の脆弱性の警告", RuleState.BROKEN, RuleUnit.COUNT, "3", "0"),
    PanelRule("fresh", "依存の更新をためない日数", RuleState.KEPT, RuleUnit.SECONDS, "172800", "604800"))

@PreviewTest @Preview(name = "phone-light", widthDp = 390, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_NO)
@Preview(name = "phone-dark", widthDp = 390, heightDp = 900, locale = "ja", uiMode = Configuration.UI_MODE_NIGHT_YES) @Composable
fun PluginSettingsWithLimitsAndActions() = InboxTheme {
    val words = OrganizationWords.forLanguage("ja")
    val fields = limitFields(limitedRules, heldSettings, words)
    val texts = fields.associate { it.rule.rule to it.opened }
    val typed = fields.associate { it.rule.rule to typedLimit(it, it.opened, words) }
    Surface {
        androidx.compose.foundation.layout.Box(Modifier.padding(24.dp)) {
            PluginSettingsForm(SettingsDraft(heldSettings), fields, texts, typed, offersRuleActions = true, isEnabled = true, words = words,
                onDraft = {}, onText = { _, _ -> })
        }
    }
}
