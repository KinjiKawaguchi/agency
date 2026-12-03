package agency.android.talk

import agency.android.client.talk.*
import agency.android.client.text.shownLabel
import agency.android.inbox.R
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

@Composable
internal fun TalkTeamFilters(base: ConversationList?, selected: Set<UnreadTeam>, words: TalkWords,
    onChange: (Set<UnreadTeam>) -> Unit,
) {
    Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceContainer, RoundedCornerShape(20.dp)).padding(12.dp)) {
        Text(words.text("head.teams"), style = MaterialTheme.typography.labelLarge)
        base?.agents?.distinctBy { UnreadTeam(it.org, it.team) }?.forEach { agent ->
            val team = UnreadTeam(agent.org, agent.team)
            FilterChip(selected = team in selected, onClick = {
                onChange(if (team in selected) selected - team else selected + team)
            }, label = { Text("${shownLabel(agent.org)} / ${shownLabel(agent.teamLabel)}") },
                shape = RoundedCornerShape(50))
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun TalkSelectedTeams(base: ConversationList?, selected: Set<UnreadTeam>, words: TalkWords,
    onRemove: (UnreadTeam) -> Unit,
) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        selected.forEach { team ->
            val name = base?.agents?.firstOrNull { it.org == team.org && it.team == team.team }?.teamLabel ?: team.team
            val label = "${shownLabel(team.org)} / ${shownLabel(name)}"
            InputChip(selected = true, onClick = { onRemove(team) }, label = { Text(label) },
                trailingIcon = { TalkIcon(R.drawable.talk_close) }, shape = RoundedCornerShape(50),
                modifier = Modifier.semantics { contentDescription = words.text("head.removeTeam", "label" to label) })
        }
    }
}
