package agency.android.talk

import agency.android.client.reading.Reading
import agency.android.client.talk.*
import agency.android.client.text.shownLabel
import agency.android.client.text.trimNodeWhitespace
import agency.android.inbox.PullToReadAgain
import agency.android.inbox.ReadFailureNotice
import agency.android.inbox.readsAgain
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp

/**
 * A reusable list pane; the host supplies navigation and an account-scoped read session. The head stays above the list, which
 * [onRetry] reads again: it is what a pull, the screen reader action and the button of a failed read do. [unreachable] says
 * that the home node could not be reached.
 */
@Composable
fun TalkListScreen(state: TalkListState, onQuery: (String) -> Unit, onRetry: () -> Unit,
    onOpen: (ConversationKey) -> Unit, modifier: Modifier = Modifier, unreachable: String? = null,
) {
    if (state.access == TalkAccess.HIDDEN) return
    val words = TalkWords.forLanguage(LocalConfiguration.current.locales[0].language)
    var teams by remember { mutableStateOf<Set<UnreadTeam>>(emptySet()) }
    var filtersOpen by remember { mutableStateOf(false) }
    val agents = state.answer.rows?.agents?.filter { teams.isEmpty() || UnreadTeam(it.org, it.team) in teams }
    Surface(modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.padding(start = 16.dp, top = 16.dp, end = 16.dp)) {
                TalkListHead(state, words, onQuery, { filtersOpen = !filtersOpen }, Modifier.readsAgain(words.text("retry"), onRetry))
            }
            if (state.access == TalkAccess.UNAVAILABLE) Text(words.text("unavailable"), Modifier.padding(16.dp))
            else PullToReadAgain(state.isReadAsked, words.text("loading"), onRetry, Modifier.weight(1f)) {
                LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(16.dp, 12.dp, 16.dp, 16.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (filtersOpen) item { TalkTeamFilters(state.base.rows, teams, words) { teams = it } }
                    if (teams.isNotEmpty()) item { TalkSelectedTeams(state.base.rows, teams, words) { teams = teams - it } }
                    item { TalkListNotices(state, words, unreachable, onRetry) }
                    if (state.answer == Reading.Loading) item { TalkSkeleton() }
                    items(agents.orEmpty(), key = { listOf(it.org, it.team, it.talkWith).joinToString(":") { value -> "${value.length}:$value" } }) { agent ->
                        TalkAgentRow(agent, state.canReadMarks, words, Modifier.readsAgain(words.text("retry"), onRetry)) { onOpen(agent.key) }
                    }
                    // The empty line is true only of a whole answer, with nothing asked after it and no ask failed.
                    if (state.answer is Reading.Complete && agents?.isEmpty() == true && state.asking == null && state.problem == null) {
                        item { Text(words.text(if (trimNodeWhitespace(state.query).isNotEmpty() || teams.isNotEmpty())
                            "head.noMatch" else "empty"), style = MaterialTheme.typography.bodyMedium) }
                    }
                }
            }
        }
    }
}

@Composable
private fun TalkListNotices(state: TalkListState, words: TalkWords, unreachable: String?, onRetry: () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        // A read the person asked for has the pull indicator instead.
        if (state.asking != null && state.answer != Reading.Loading && !state.isReadAsked) LinearProgressIndicator(Modifier.fillMaxWidth().semantics {
            contentDescription = words.text(if (trimNodeWhitespace(state.query).isEmpty()) "list" else "searching")
        })
        state.problem?.let { problem ->
            val why = if (trimNodeWhitespace(state.query).isNotEmpty()) words.text("searchFailed")
                else unreachable?.takeIf { problem == TalkProblem.UNREACHABLE } ?: words.text("readFailed")
            ReadFailureNotice(why, words.text("retry"), onRetry)
        }
        (state.answer as? Reading.Partial)?.missing?.map { it.part }?.let { unavailable ->
            Text(words.text("teamsMissing"), style = MaterialTheme.typography.bodySmall)
            unavailable.forEach { team -> Text(words.text("missing", "org" to shownLabel(team.org),
                "team" to shownLabel(team.team)), style = MaterialTheme.typography.bodySmall) }
        }
    }
}

@Composable
private fun TalkSkeleton() {
    Column(Modifier.testTag("talk-skeleton").semantics { progressBarRangeInfo = ProgressBarRangeInfo.Indeterminate }, verticalArrangement = Arrangement.spacedBy(22.dp)) {
        repeat(4) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Box(Modifier.size(32.dp).background(MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(50)))
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(.4f, .3f, .85f).forEach { width ->
                        Box(Modifier.fillMaxWidth(width).height(12.dp).background(MaterialTheme.colorScheme.outlineVariant))
                    }
                }
            }
        }
    }
}
