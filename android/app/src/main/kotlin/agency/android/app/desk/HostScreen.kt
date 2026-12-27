package agency.android.app.desk

import agency.android.shell.*
import agency.android.app.notices.NoticeOpening
import agency.android.app.notices.missingRequestKey
import agency.android.app.settings.HostSettings
import agency.android.app.settings.devices.DEVICES_ROW
import agency.android.app.R
import agency.android.app.admission.SetupScreen
import agency.android.app.held.heldApprovalUi
import agency.android.client.text.shownLabel
import agency.android.app.enrollment.PairingCard
import agency.android.client.inbox.RequestKey
import agency.android.inbox.*
import agency.android.inbox.item.*
import agency.android.inbox.item.explanation.LocalPageLibraries
import agency.android.inbox.decision.*
import agency.android.inbox.layout.InboxLayoutScreen
import agency.android.app.talk.host.rememberFieldVoice
import agency.android.talk.voice.FieldVoice
import agency.android.talk.voice.LocalFieldVoice
import agency.android.talk.voice.SpokenField
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.semantics.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect

@Composable
internal fun HostScreen(model: HostModel) {
    val state by model.state.collectAsState()
    val departure by model.departure.state.collectAsState()
    // Back during a connection the person asked for changes their mind about that home. A connection the app began by itself is not theirs to take back: Back leaves the app.
    BackHandler(enabled = state.address == null && state.busy && !state.disconnecting && state.keptAddress == null) { model.departure.request() }
    Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing).imePadding()) {
        if (state.address == null) SetupScreen(state.busy, state.problem, model::connect, filledAddress = state.keptAddress,
            recovery = if (state.recoveryAddress != null || state.disconnecting) {
                { CredentialRecovery(state, model, departure == null) }
            } else null)
        else ConnectedDesk(state, model, departure == null)
        departure?.let { DisconnectDialog(it, model.departure::confirm, model.departure::cancel) }
    }
}

@Composable
private fun ConnectedDesk(state: HostState, model: HostModel, interactive: Boolean) {
    val talk by model.talk.state.collectAsState()
    var chosen by remember(state.address) { mutableStateOf(AppEntry.INBOX) }
    var settingsRow by remember(state.address) { mutableStateOf<String?>(null) }
    val entries = listOfNotNull(AppEntry.INBOX,
        AppEntry.TALK.takeIf { state.canTalk && !talk.denied },
        AppEntry.ORGANIZATION.takeIf { state.organizations != null }, AppEntry.SETTINGS)
    val selected = if (talk.visible) AppEntry.TALK else chosen.takeIf { it != AppEntry.TALK && it in entries } ?: AppEntry.INBOX
    fun select(entry: AppEntry) {
        if (!interactive || entry == selected) return
        if (entry == AppEntry.TALK) model.openTalk() else model.talk.hide()
        chosen = entry
    }
    BackHandler(enabled = selected == AppEntry.ORGANIZATION || selected == AppEntry.SETTINGS) { select(AppEntry.INBOX) }
    ReadsOnReturn(model::readOnReturn)
    OpensTappedNotice(state, model, talk.denied) { opening ->
        when (opening) {
            is NoticeOpening.Request -> { select(AppEntry.INBOX); model.open(opening.entry) }
            is NoticeOpening.Conversation -> { model.openTalk(opening.key); chosen = AppEntry.INBOX }
            NoticeOpening.Inbox -> select(AppEntry.INBOX)
            is NoticeOpening.Missing -> { select(AppEntry.INBOX); model.showMissing(opening.target) }
            NoticeOpening.Devices -> { model.talk.hide(); chosen = AppEntry.SETTINGS; settingsRow = DEVICES_ROW }
            NoticeOpening.HeldChanges -> { select(AppEntry.INBOX); model.showHeldChanges() }
            else -> Unit
        }
    }
    AppShell(selected, entries, interactive, ::select) {
        Column {
            Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp)) {
                TextButton(onClick = { model.departure.request() }, enabled = interactive) { Text(stringResource(R.string.change_node)) }
            }
            when (selected) {
                AppEntry.INBOX -> ConnectedInbox(state, model, interactive, Modifier.weight(1f))
                AppEntry.TALK -> HostTalkScreen(talk, model, interactive, Modifier.weight(1f))
                AppEntry.ORGANIZATION -> state.organizations?.let { organizations ->
                    // One talk per admitted session, so that the organization screens read the agents to talk to once.
                    val orgTalk = remember(organizations, state.canTalk, talk.denied) { model.organizationTalk()?.takeIf { !talk.denied } }
                    HostOrganizations(organizations, orgTalk, onOpenInbox = { select(AppEntry.INBOX) }, onSelect = null)
                }
                AppEntry.SETTINGS -> HostSettings(interactive, state, { select(AppEntry.INBOX) }, addThisAppTo(model, ::select), { model.departure.request() }, settingsRow, { settingsRow = null }, { select(AppEntry.ORGANIZATION) })
            }
        }
    }
}

@Composable
private fun ConnectedInbox(state: HostState, model: HostModel, interactive: Boolean, modifier: Modifier) {
    val snapshot = state.read.snapshotSoFar()
    val words = InboxWords.forLanguage(LocalConfiguration.current.locales[0].language)
    val heldNames = rememberHeldNames(state)
    val entry = snapshot?.entries(words, heldNames)?.firstOrNull { it.key == state.selected }
    val item = entry?.request?.let { request ->
        entry.team?.let { snapshot.requestItem(RequestKey(entry.org, it, request.id)) }
    }
    val decisions = state.decisions
    // An approval is offered only to the owner toward a node that takes approvals, and only for a change the app words from its fields.
    // Nor is one offered on what a failed read left standing.
    val approval = decisions?.heldApproval?.takeIf { snapshot?.me?.takesHeldApprovals == true && state.readProblem == null }?.let { controller ->
        val orgs = snapshot?.me?.orgs.orEmpty()
        heldApprovalUi(controller, heldNames, words.held, { org -> orgs.firstOrNull { it.id == org }?.label?.let(::shownLabel) ?: org }, model::refresh)
    }
    val rootSelection: (@Composable () -> Unit)? = entry?.takeIf { it.change != null }?.let { root ->
        { RootChangeScreen(root, model::back, approval) }
    }
    BackHandler(enabled = state.selected != null || decisions?.session?.state?.selected != null) {
        if (state.selected != null) model.back()
        else decisions?.session?.let { it.change(it.state.copy(selected = null, confirmation = null)) }
    }
    // The answer field of a request speaks as talk's composer does: the same microphone, recognition and settings.
    val voice = remember(interactive) { inboxVoice(interactive) }
    val rereading = InboxRereading(state.isReadAsked, state.readProblem?.let { stringResource(problemWords(it)) })
    CompositionLocalProvider(LocalPageLibraries provides state.pageLibraries, LocalFieldVoice provides voice) { Column(modifier) {
        if (snapshot != null) PairingCard(state.enrollment, snapshot.me.orgs, state.org, state.busy || !interactive,
            model::selectOrg, model::requestDevice, model::refresh)
        if (state.recoveryAddress != null) CredentialRecovery(state, model, interactive)
        else state.problem?.let { ProblemText(it) }
        missingRequestKey(state.namedMissing, state.read)?.let {
            Text(words.text(it), Modifier.padding(horizontal = 16.dp, vertical = 8.dp).semantics { liveRegion = LiveRegionMode.Polite })
        }
        if (decisions != null) {
            DecisionInboxScreen(decisions.session, DecisionInboxRead(decisions.session.state.scope, state.read, rereading),
                ready = !state.busy && interactive, onRetry = model::readAgain, onRootChange = model::open,
                modifier = Modifier.weight(1f), canSign = { it.org in decisions.readyOrgs },
                extraSelection = rootSelection, onRequestOpen = model::back, heldNames = heldNames,
                asked = state.askedConditions, onAskedShown = model::askedConditionsShown, initialList = state.list)
        } else InboxLayoutScreen(hasSelection = entry != null, modifier = Modifier.weight(1f), list = { layout ->
            InboxScreen(state.read, state.list, model::listChanged, model::readAgain, model::open, showExcerpt = layout.isSplit, heldNames = heldNames,
                asked = state.askedConditions, onAskedShown = model::askedConditionsShown, rereading = rereading)
        }, item = { layout ->
            // Where the list is beside it, the list says the failure; an item alone on the screen says it itself.
            val failure: @Composable () -> Unit = {
                rereading.failure?.takeIf { !layout.isSplit }?.let { ReadFailureNotice(it, words.text("failed.retry"), model::readAgain) }
            }
            if (item != null) InboxItemScreen(item, state.drafts[item.key] ?: ItemDraft(item.key), canSend = false,
                onDraftChange = model::draftChanged, onRespond = {}, onBack = model::back,
                onTeam = { model.filterTeam(item.key) }, onRetry = model::readAgain, layout = layout, afterHeader = failure)
            else if (entry?.change != null) Column {
                failure()
                RootChangeScreen(entry, model::back, approval)
            }
        })
    } }
}

private fun inboxVoice(interactive: Boolean): @Composable (SpokenField) -> FieldVoice? =
    { field -> rememberFieldVoice(field, observed = null, visible = { interactive }) }

private fun problemWords(problem: HostProblem): Int = when (problem) {
    HostProblem.ADDRESS -> R.string.problem_address
    HostProblem.SIGN_IN -> R.string.problem_sign_in
    HostProblem.KEPT_SIGN_IN -> R.string.problem_kept_sign_in
    HostProblem.CONNECTION -> R.string.problem_connection
    HostProblem.UPDATE_APP -> R.string.problem_update_app
    HostProblem.UPDATE_NODE -> R.string.problem_update_node
    HostProblem.HARDWARE -> R.string.problem_hardware
    HostProblem.ENROLLMENT -> R.string.problem_enrollment
    HostProblem.ACCOUNT_CHANGED -> R.string.problem_account
    HostProblem.DECISION_NOT_KEPT -> R.string.problem_decision_not_kept
    HostProblem.TALK_DISCARD -> R.string.problem_talk_discard
    HostProblem.SAVED_DECISIONS -> R.string.problem_saved_decisions
    HostProblem.LABEL -> R.string.problem_label
}

@Composable
internal fun ProblemText(problem: HostProblem) {
    val discard = problem == HostProblem.TALK_DISCARD
    Text(stringResource(problemWords(problem)),
        modifier = if (discard) Modifier.semantics { liveRegion = LiveRegionMode.Polite } else Modifier,
        color = if (discard) MaterialTheme.colorScheme.onSurfaceVariant else MaterialTheme.colorScheme.error)
}

/** Reads once each time the app comes to the front again after it was away from it, and not when it is first shown. */
@Composable
internal fun ReadsOnReturn(read: () -> Unit) {
    var wasAway by remember { mutableStateOf(false) }
    LifecycleEventEffect(Lifecycle.Event.ON_STOP) { wasAway = true }
    LifecycleEventEffect(Lifecycle.Event.ON_START) {
        if (wasAway) {
            wasAway = false
            read()
        }
    }
}

/** What 「この端末を登録」 in the settings does (agency#2478): the inbox's pairing card is on that org, and the inbox is what is shown. */
internal fun addThisAppTo(model: HostModel, select: (AppEntry) -> Unit): (String) -> Unit = { org ->
    model.selectOrg(org)
    select(AppEntry.INBOX)
}
