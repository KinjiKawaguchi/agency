package agency.android.app.desk

import agency.android.app.R
import agency.android.client.reading.Reading
import agency.android.talk.TalkWorkspace
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner

@Composable
internal fun HostTalkScreen(state: HostTalkState, model: HostModel, interactive: Boolean, modifier: Modifier) {
    BackHandler {
        if (state.selected != null) model.talk.select(null) else model.talk.hide()
    }
    val owner = LocalLifecycleOwner.current
    var resumed by remember(owner) { mutableStateOf(owner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)) }
    DisposableEffect(owner) {
        val observer = LifecycleEventObserver { _, _ ->
            resumed = owner.lifecycle.currentState.isAtLeast(Lifecycle.State.RESUMED)
        }
        owner.lifecycle.addObserver(observer)
        onDispose { owner.lifecycle.removeObserver(observer) }
    }
    val host by model.state.collectAsState()
    val client = state.client
    if (client != null) TalkWorkspace(client, state.selected, model.talk::select, model.talk::deny, modifier,
        active = resumed && LocalWindowInfo.current.isWindowFocused && interactive, refresh = state.refresh, readMarks = state.readMarks,
        writing = { conversation, agent, read -> host.messages?.let {
            agency.android.app.talk.host.hostMessageWriting(it, conversation, agent, interactive,
                { it.refresh(); read(); model.refreshTalk() }, { model.talk.hide(); model.selectOrg(conversation.org) },
                visible = { model.talk.state.value.let { now -> now.visible && now.client === client &&
                    now.selected == conversation.key } && model.state.value.messages === it &&
                    model.departure.state.value == null }, onNavigation = model.talk::onNavigation)
        } }, reads = model.talk.io, returns = state.returns, onListPulled = model::refresh,
        unreachable = stringResource(R.string.problem_connection))
    else Column(modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (state.session == Reading.Loading) LinearProgressIndicator(Modifier.fillMaxWidth())
        state.problem?.let {
            ProblemText(it)
            TextButton(onClick = model::openTalk, enabled = interactive) { Text(stringResource(R.string.read_again)) }
        }
    }
}
