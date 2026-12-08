package agency.android.organization.member

import agency.android.client.organization.ChartMember
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.OrganizationChart
import agency.android.client.text.shownLabel
import agency.android.organization.OrganizationWords
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/**
 * The page of a person or an agent, opened from the unit page: the kind, the units they are in and what the protocol lets them do today.
 * `via` is the unit it was opened from, which "back" goes to; `isRootNode` is the viewer's node holding the org's root key (`null`: not known).
 */
@Composable
internal fun MemberPage(chart: OrganizationChart, memberId: String, via: String?, isRootNode: Boolean?,
    onBack: () -> Unit, onOpenUnit: (String) -> Unit) {
    val words = OrganizationWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val member = chart.members.find { it.id == memberId }
    val from = chart.units.find { it.id == via }?.let { shownLabel(it.label) } ?: words.text("page.back")
    Column(Modifier.fillMaxSize().testTag("member-page").verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(Modifier.tappable(onBack), verticalAlignment = Alignment.CenterVertically) {
            Text(words.text("person.back", "unit" to from), color = MaterialTheme.colorScheme.primary)
        }
        if (member == null) {
            Text(words.text("person.notFound.title"), style = MaterialTheme.typography.titleLarge, modifier = Modifier.semantics { heading() })
            Text(words.text("person.notFound.text"))
            return@Column
        }
        Text(shownLabel(member.label), style = MaterialTheme.typography.headlineSmall, modifier = Modifier.semantics { heading() })
        Text(words.text(if (member.kind == ChartMemberKind.AGENT) "person.kinds.agent" else "person.kinds.person"),
            color = MaterialTheme.colorScheme.onSurfaceVariant)
        Places(chart, member, words, onOpenUnit)
        Permissions(chart, member, isRootNode, words)
    }
}

@Composable
private fun Places(chart: OrganizationChart, member: ChartMember, words: OrganizationWords, onOpenUnit: (String) -> Unit) {
    val places = placesOf(chart, member)
    if (places.isEmpty()) return
    Section(words.text("person.where.title")) {
        places.forEach { place ->
            val tags = listOf(
                if (places.size > 1) words.text(if (place.isMain) "person.where.main" else "person.where.also") else "",
                if (place.isHead) words.text("person.where.head") else "",
            ).filter { it.isNotEmpty() }
            Row(Modifier.fillMaxWidth().tappable { onOpenUnit(place.unit.id) }, verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween) {
                Text(shownLabel(place.unit.label), color = MaterialTheme.colorScheme.primary)
                Text(tags.joinToString(" · "), color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}

@Composable
private fun Permissions(chart: OrganizationChart, member: ChartMember, isRootNode: Boolean?, words: OrganizationWords) {
    Section(words.text("person.permissions.title")) {
        permissionsOf(member.kind, chart.viewer == member.id, isRootNode).forEach { permission ->
            Text(words.text("person.permissions.line", "label" to words.text("person.permissions.${permission.key}"),
                "value" to words.text("person.permissions.${permissionValueKey(permission, member.kind)}")))
        }
    }
}

@Composable
private fun Section(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(title, style = MaterialTheme.typography.titleMedium, modifier = Modifier.semantics { heading() })
        HorizontalDivider()
        content()
    }
}

/** A tap target of the minimum height whose content starts at the page's edge, whatever the width of its text. */
private fun Modifier.tappable(onClick: () -> Unit): Modifier = heightIn(min = 48.dp).clickable(role = Role.Button, onClick = onClick)
