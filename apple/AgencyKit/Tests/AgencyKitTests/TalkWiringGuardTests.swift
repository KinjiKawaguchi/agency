import Foundation
import Testing

/// The talk with agents is made of stores and rules that `AgencyModel` tests, and of lines in SwiftUI and app files that no test here compiles: that the
/// stores are made for the home node's client, that the kept messages are sent while the app is in front and when it leaves, that a conversation sends
/// what is kept and due, and that what is kept for a home node goes when it is forgotten. A line that is missing leaves a message "Sending…" for good or a
/// draft on a phone that forgot the node, and nothing else fails, so the source is read here, as `TicketsScreenGuardTests` does.
@Suite("The app wires the talk with agents")
struct TalkWiringGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    private static let F = "AgencyKit/Sources/AgencyUI/Devices/CustodyFixSheet.swift"

    /// What each file has to say, each with why.
    static let required: [(file: String, code: String, why: String)] = [
        ("Shared/Native/NativeSession.swift", "talk = TalkStore(source: client, search: client)", "the list reads the home node's client, and its search and read marks go to it"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", ".onChange(of: filter.query, initial: true) { _, typed in store.search.update(typed: typed, isOffered: store.offersSearch) }", "the words typed are asked of the node when it lists the search"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "let shown = TalkList.shown(store.agents, named: named, by: filter)", "the rows are the model's: the node's when it searched, and what the words and the teams leave here when it did not"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "if isNodeSearch { TalkSearchLine(search: store.search) }", "a search under way or failed says so over the rows"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "if let unread = words.unread { UnreadMark(count: unread) }", "a row draws the count the node gave, and none it did not"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", ".accessibilityLabel(words.spoken)", "a row shows the state by its mark alone, so a screen reader is told it in words"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "if point.isEndOnScreen, let newest = point.newest { onNewestSeen?(newest) }", "the read mark moves only once the end of the thread has been on the screen"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "await talk.markRead(org: org, team: team, talkWith: talkWith, through: entry)", "the mark goes to the talk store, which sends it once for each newest entry"),
        ("Shared/Native/NativeSession.swift", "messageOutbox = MessageOutbox(storage: FileMessageOutboxStorage(host: homeNode.host), submitter: client)", "the kept messages are in a file of the home node and go to its client"),
        ("Shared/Native/NativeSession.swift", "messageSigner = signer.map { DeviceMessageSigner(poster: client, signer: $0) }", "a message is signed with the same device key as a decision, and without one nothing is signed"),
        ("Shared/Native/NativeSession.swift", "await messageOutbox.signInRan()", "what waited for the sign-in goes when it ran"),
        ("Shared/Native/NativeSession.swift", "await talk.refresh()", "the list is read again after the sign-in"),
        ("Shared/Shell/ShellModel.swift", "await messages.flush()", "the kept messages are sent while the app is in front"),
        ("Shared/Shell/ShellModel.swift", "OutboxBackground.finish(decisions: session.desk.outbox, messages: session.messageOutbox)", "what is due is sent in the time the system gives when the app leaves, the decisions and the messages in one call"),
        ("Shared/Native/OutboxBackground.swift", "guard decisions.hasSignedEntries || messages.hasSignedEntries else { return }", "a message kept with no decision kept is sent when the app leaves"),
        ("Shared/Native/OutboxBackground.swift", "await decisions.flush() await messages.flush() scheduleLater(decisions: decisions, messages: messages) time.end()", "the messages are sent in the time the system gives, where the app is suspended (the iPhone's branch)"),
        ("Shared/Native/OutboxBackground.swift", "Task { await decisions.flush() await messages.flush() }", "and where it is not (the Mac's branch)"),
        ("Shared/Native/OutboxBackground.swift", "BackgroundSending.earliest(decisions.retryAt, messages.retryAt)", "one later run is asked for, at the earlier of the two dates: a second request would replace the decisions' pending one"),
        ("Shared/Widget/BackgroundOutbox.swift", "BackgroundSending.runMessages(storage: messageStorage, submitter: client)", "the run the system wakes the app for sends the kept messages too"),
        ("Shared/Widget/BackgroundOutbox.swift", "guard hasDecisions || hasMessages, tokens.current() != nil else { continue }", "a node with messages kept and no decision is sent to"),
        ("Shared/Widget/BackgroundOutbox.swift", "let hasMessages = (try? messageStorage.load())?.isEmpty == false", "what is kept as messages is read from its own file"),
        ("Shared/Widget/BackgroundOutbox.swift", "if hasMessages { retries.append(", "the messages are sent when there are any"),
        ("Shared/Widget/BackgroundOutbox.swift", "if hasDecisions { retries.append(", "the decisions are sent when there are any"),
        ("Shared/Shell/ShellScreen.swift", "talk: talkKit", "the organization screen is given the talk"),
        ("Shared/Shell/ShellScreen.swift", "deviceCustody: signer?.custody", "the talk knows where the phone's key is kept from the signer, and that it has none when there is no signer"),
        ("Shared/HomeNodeStore.swift", "FileMessageOutboxStorage.forget(host: host)", "a forgotten node leaves no message on the phone"),
        ("Shared/HomeNodeStore.swift", "TalkDraftDefaults.forget(host: host)", "a forgotten node leaves no draft on the phone"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if let words = access.words", "a phone the node refuses gets the reason and no composer"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", ".keyboardShortcut(.return, modifiers: .command)", "Command-Return sends; a plain Return is a line feed, and is the Return that confirms a Japanese conversion"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "Button { focusAcrossSigning = .sending(fieldFocused: isFocused) Task { await store.send() } }", "the button sends"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if let failure = store.sendFailure {", "why a message was not kept is said"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if let words = store.textProblem?.composerWords {", "why the words cannot be signed is said before anything is signed"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "Button(Ja.Desk.signInAgain, action: onSignInAgain)", "a conversation whose sign-in ended can run it again"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "await store.sendAgain(id)", "send again sends the same signed message"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "store.discard($0)", "discard lets go of the message"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "TalkAccess.resolve(agent, deviceCustody: kit.deviceCustody)", "the composer is by the key and the node's custody"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "case .item(.reply(let item)): reply(item.at.date, note: item.isWrittenAgain ? Ja.Talk.writtenAgain : nil) { SafeMarkdownView(document: item.text)", "the agent's reply is drawn as simple Markdown, as the web draws it: known blocks only, HTML as text, links only as LinkedText allows, selectable"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "AuthoredText(text: text).font(.body).multilineTextAlignment(.leading)", "the owner's own words go through AuthoredText: never read as Markdown, links only as LinkedText allows, selectable"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "Pasteboard.copy(words)", "a whole message is copied from its menu, as written"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "case .item(.held(_, let at, _)): reply(at.date) { held }", "a held reply says in words that it was held"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "entryLayout(who: Ja.Talk.youWrote, time: time, face: Face(label: Ja.Talk.youWrote, kind: .human, size: .small), isOwners: true", "the owner's own rows carry no note: it says what the agent did"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "reply(item.at.date, note: item.isWrittenAgain ? Ja.Talk.writtenAgain : nil)", "a reply the agent wrote again carries the web's note, and only a reply does"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "Text(note).font(.caption).foregroundStyle(.secondary).wrapping()", "on a narrow line the note goes under the head, whole: it is never cut"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "MessageRow( entry: entry, agent: store.label, line: store.stateLine(of: entry), refusal: store.refusalLine(of: entry), isBusy: store.isSigning,", "the thread's buttons know that a message is being signed, and a refused one says its cause in the glossary's words"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "onWriteAgain: onWriteAgain, onSeeAgents: onSeeAgents", "the thread hands the two next steps of a refusal to its rows"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "onWriteAgain: { _ = store.writeAgain($0) }, onSeeAgents: onSeeAgents,", "write again puts the words back in the composer"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "Button(Ja.Talk.Refusal.writeAgain) { onWriteAgain?(refusal.messageID) }.buttonStyle(.bordered).font(.subheadline).disabled(isBusy)", "write again for a message that expired, which waits while a message is signed"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "case .seeAgents? where onSeeAgents != nil: IconButton(name: .agent, word: Ja.Talk.Refusal.seeAgents) { onSeeAgents?() }", "the agents there are, for a message to one that takes none"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "conversation(of: $0, onSeeAgents: { conversations = [] })", "a pushed conversation goes back to the list; one beside it offers no such step"),
        ("Shared/Shell/ShellScreen.swift", "devices: session.devices, openDevices: { [router = model.router] in router.openSettings(row: .devices) }", "the way to fix a key the team does not take reads and removes this device through the devices store, and its list is the devices row of the settings"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "onHowToFix: keyFix == nil ? nil : { isFixingKey = true },", "直し方 is offered only where there are devices to read"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "CustodyFixSheet(store: keyFix.devices, device: store.ownDevice.named, onOpenList: keyFix.openList)", "the sheet names the device the app is on"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "case .howToFix? where onHowToFix != nil: Button(Ja.Talk.Refusal.howToFix) { onHowToFix?() }", "the key a team does not take has the word button to its way to fix"),
        ("AgencyKit/Sources/AgencyUI/Devices/CustodyFixSheet.swift", "case .atHand(let id): if let other = fix.others.first(where: { $0.id == id }) { steps(fix, other) }", "removing this device is offered only once a device that can add it again is said to be at hand"),
        ("AgencyKit/Sources/AgencyUI/Devices/CustodyFixSheet.swift", "if !fix.hasOther { notNow(Ja.Talk.Refusal.Fix.noneRegistered,", "and never when there is none"),
        (F, "Button(Ja.Talk.Refusal.Fix.yes) { answer = .atHand(other.id) } Button(Ja.Talk.Refusal.Fix.no) { answer = .notAtHand }", "with one device: yes is that it is at hand, no is that none is"),
        (F, "ForEach(fix.others) { other in choice(other.label, hasCheck: true) { answer = .atHand(other.id) } }", "with several: a row is the one that is at hand"),
        (F, "choice(Ja.Talk.Refusal.Fix.noneAtHand, hasCheck: false) { answer = .notAtHand }", "and the last row is that none is"),
        (F, "pointer: fix.others.count == 1 ? Ja.Talk.Refusal.Fix.comeBack(fix.others[0].label) : Ja.Talk.Refusal.Fix.comeBackWithOneOfThem, showsList: false", "none at hand says where to come back from, by the one device or by one of them, and has no link to the list"),
        (F, "if !leftOut.isEmpty { Text(Ja.Talk.Refusal.Fix.returnsOnly(fix.returnsTo(by: other).joined(separator: \"、\"), left: leftOut.joined(separator: \"、\")))", "the orgs it does not come back to are named, and only when there are some"),
        (F, "let isRemoved = store.didRemoveThisDevice", "the last step waits for the removal that took effect"),
        (F, "isDimmed: !isRemoved)", "and is dimmed until then"),
        (F, "Button(Ja.Talk.Refusal.Fix.toTheList) { onClose() onOpenList() }", "the link to the list closes the sheet and opens the list"),
        ("AgencyKit/Sources/AgencyUI/Devices/CustodyFixSheet.swift", "RemovalConfirmation(plan: plan) { isConfirming = false Task { await store.remove(row) }", "the removal asks for the confirmation of the devices list and is the store's own"),
        ("Shared/Shell/ShellScreen.swift", "drafts: drafts, ownDevice: .current", "the sentence of a key this team does not take names the device the app is on"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", ".buttonStyle(.bordered) .font(.subheadline) .disabled(isBusy)", "and wait for it: nothing is sent or put in the composer meanwhile"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "if pending.canSendAgain { Button(Ja.Outbox.sendAgain) { onSendAgain?(pending.id) } }", "send again for a message that was tried"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "if pending.canDiscard { Button(Ja.Outbox.discard, role: .destructive) { onDiscard?(pending.id) } }", "discard only for one refused for good"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "if isOwners { Theme.gaugeFrame.frame(width: 2) }", "the owner's own entries are marked by a rule at their left, with no bubble"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "if entry.hasProblem {", "a message the node refused or let expire is said in the warning colour with a rule"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "Icon(.lock, size: 16).foregroundStyle(Theme.warning)", "a held reply is drawn by the app with a lock, never by the agent's words"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "Face(label: store.label, kind: .agent, presence: store.presence, size: .large)", "the agent's face has the ring of the state its team gives, and none for a state it does not give"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "if store.hasRead { TalkContent(store: store, openTarget: openTarget, onOpen: onOpen) }", "the list is drawn once the node has answered, under a heading that stays while it is read"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "} else if !store.hasRead { TalkRowsLoading() }", "the shape of the rows, and nothing counted, while the node has not answered"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "Text(Ja.Talk.teamsMissing).font(.subheadline).wrapping()", "the sentence that says agents are missing wraps and is never cut"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "Text(Ja.Talk.missing(org: $0.org, team: $0.team))", "the teams that could not be read are named under the notice"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "if store.saysNobodyTakesMessages {", "\"no agent takes messages\" is said only when every team was read"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "TalkListHead( agents: store.agents, shown: shown, unread: TalkList.totalUnread(store.agents, unavailable: store.unavailable), filter: $filter, showsCounts: store.unavailable.isEmpty, isNodeSearch: isNodeSearch )", "the numbers are left out while a team could not be read: its agents are not in the list, so they would be a floor that looks like the count"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "Face(label: agent.label, kind: .agent, presence: words.presence)", "a row's face has the ring of the state its team gives, and none for a state it does not give"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", ".accessibilityLabel(words.spoken)", "a screen reader says the name, team, state, a reply awaited and the last move, not the ring alone"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkListHead.swift", "if showsCounts { counts }", "the head counts only when the list is whole"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "Button(action: onSeeInOrg) { Text(Ja.Talk.seeInOrg)", "the head links to the agent's place on the org screen, in the glossary's words"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "onSeeInOrg = kit.seeInOrg.map { open in { open(UnitRoute(org: agent.org, unit: agent.team)) } }", "the link names the unit of the agent's team in the agent's org, as the web's link does"),
        ("Shared/Shell/ShellScreen.swift", "if session.orgChart.hasUnits { seeInOrg = { router.openUnit(org: $0.org, unit: $0.unit) } }", "the link is offered only once the page of units is, and leads to the router's unit"),
        ("Shared/Shell/ShellScreen.swift", "seeInOrg: seeInOrg", "the talk is given the link"),
        ("Shared/Shell/ShellScreen.swift", "unitToOpen: Bindable(model.router).unitToOpen,", "the organization screen is given the unit it is asked to open on"),
        ("Shared/Shell/ShellScreen.swift", "unitPage: session.unitPage,", "the organization screen is given what the tabs of a unit draw: the tasks, the numbers and the budgets, so that each tab is offered"),
        ("Shared/Native/NativeSession.swift", "budgets: UnitBudgetKit(budgets: UnitBudgetsStore(source: client), spend: TeamSpendStore(source: client), funding: OrgFundingStore(source: client), change: UnitBudgetChangeStore(source: client))", "the unit budgets are read from the home node"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "UnitsPage(store: orgChart, unitPage: unitPage, talk: talkEntry, toOpen: $unitToOpen, onOpenRequest: onOpenRequest, onOpenInbox: onOpenInbox, onSignInAgain: onSignInAgain)", "the page of units takes the unit the link names, and shows a request the viewer's answer holds up"),
        ("Shared/Shell/ShellScreen.swift", "onOpenRequest: { model.router.openRequest($0) }, onOpenInbox: { model.router.openInbox() },", "the organization screen opens a request of the viewer on the desk, and the whole inbox from the owner's own page"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", ".notice(Theme.warning)", "an agent that is not running is a notice with a rule at its left, not a box"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "EntryDivider(isDashed: isKept)", "an entry kept on this device has a dashed line under it"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "Button { onOpen(TalkTarget(agent)) }", "a row opens its own agent's conversation"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "talk.store.agent(org: target.org, team: target.team, talkWith: target.talkWith)", "the conversation opened is the one tapped, never the first"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "list(open: nil) { conversations.append($0) }", "on a phone a row pushes the conversation over the list"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "TalkSplit(list: list(open: conversations.last) { conversations = [$0] }, pane: pane)", "beside the list a row replaces the open conversation, and the list marks the one that is open"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", ".navigationTitle(Ja.Talk.menu)", "the list is the root of the pushed conversations, so the back button of a conversation reads チャット, the entry's own name"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "geometry.size.width >= Theme.splitFrom", "whether the conversation stands beside the list is read from the layout pass, from the width the units share"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "conversation(of: target).id(target)", "a conversation chosen in its place starts with its own state, not the earlier one's"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "} else if talk.store.hasRead && !talk.store.agents.isEmpty {", "the pane asks to choose a conversation only when the list has agents: not while it is read, not when it failed, not when nobody can be talked to"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "isOpen: TalkTarget(agent) == openTarget", "the row of the open conversation is marked, and none is when the filter leaves it out"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", ".accessibilityAddTraits(isOpen ? [.isButton, .isSelected] : .isButton)", "a screen reader hears that the row is the open one"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "return talk.entry { onOpenConversation(ConversationRoute(org: $0.org, team: $0.team, talkWith: $0.talkWith)) }", "a card's button shows the conversation in the talk entry"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", ".task { await talk.store.refresh() }", "the list is read when the entry opens"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkTarget.swift", "IconButton(name: .chat, word: Ja.Talk.talkToAgent(agentLabel), action: action)", "\"Talk to\" beside an agent is the speech-bubble icon alone, 44 points across, and its word with the agent's name is what VoiceOver reads and the pointer shows"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/MemberPageView.swift", "if let talk { TalkToButton(agentLabel: member.label) { onTalk(talk) } }", "the head of an agent's page has the same icon button, and none for an agent the node does not list"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitParticipantsView.swift", "TalkToButton(agentLabel: row.person.label) { onTalk(talk) }", "a participant of a unit's state tab has the same icon button, which opens that participant's conversation"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "UnitsPage(store: orgChart, unitPage: unitPage, talk: talkEntry,", "the page of units is given the talk, so that a member of a unit offers \"Talk to\""),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", ".disabled(store.isSigning)", "the field cannot be typed in while Face ID is asked: `send()` clears the draft once the message is kept, and words typed meanwhile would go with it"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", ".disabled(!store.canSend)", "the button sends only what `canSend` says"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "await outbox.flush() await store.refresh()", "a conversation sends what is kept and due before it reads, so that the thread says what the node holds after it"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "ForEach(store.shownThread) { entry in", "the thread draws what is not folded, the newest last"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "Button(Ja.Talk.earlier(store.hiddenCount)) { store.showAll() }", "the folded entries are one tap away"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "if let waiting = store.waitingLine {", "the box says a reply is awaited while the node says so"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", ".defaultScrollAnchor(.bottom)", "a conversation opens at its newest entry"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "Text(Ja.Talk.Composer.placeholder(store.label))", "the box names the agent in the web's words"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if store.isNearCharacterLimit { count }", "the count against the limit is said only near it"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if store.isSigning { ProgressView() } else { Icon(.send) }", "the send button is an icon, and a progress mark while the words are signed"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", ".accessibilityLabel(Ja.Talk.Composer.send)", "and says its word to VoiceOver and the pointer"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if let voice { VoiceMicButton(voice: voice) }", "the mic is an icon in the row of the field and the send button"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "openSettings: kit.openSettings", "the conversation's microphone can show the voice row of the settings"),
        ("Shared/Shell/ShellScreen.swift", "router.openSettings(row: .voice)", "and what it shows is the voice row"),
        ("Shared/Native/SettingsEntry.swift", "case .voice: VoiceSettingsPage(voice: voice)", "which the settings have a screen for"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsPages.swift", "SettingsSwitch(Ja.Settings.Voice.use, isOn: Binding(get: { voice.isOn }, set: { voice.turn($0) }))", "where voice is switched on and off"),
        ("AgencyKit/Sources/AgencyUI/Settings/SettingsPages.swift", ".modifier(AsksVoiceConsent(isAsking: voice.question != nil, agree: { voice.agree() }, cancel: { voice.cancel() }))", "the switch and the language ask there before audio may leave the device"),
        ("AgencyKit/Sources/AgencyUI/Talk/VoiceControls.swift", ".modifier(AsksVoiceConsent(isAsking: voice.isAsking, agree: { Task { await voice.agree() } }, cancel: { voice.cancel() }))", "the mic asks where it was pressed"),
        ("AgencyKit/Sources/AgencyUI/Talk/VoiceConsent.swift", "onDismiss: { guard hasAgreed else { return } hasAgreed = false agree() }", "what agreeing goes on to do is done once the question is gone, and only after an agreement"),
        ("AgencyKit/Sources/AgencyUI/Talk/VoiceConsent.swift", "set: { if !$0 && !hasAgreed { cancel() } }", "closing the question another way is not an agreement"),
        ("AgencyKit/Sources/AgencyUI/Talk/VoiceConsent.swift", "VoiceConsentSheet(device: .here, onAgree: { hasAgreed = true }, onCancel: cancel)", "only the agree button agrees"),
        ("AgencyKit/Sources/AgencyUI/Desk/DecideBox.swift", "if let voice, !isStatic { VoiceControls(voice: voice) }", "the mic of a decision has the question beside it"),
        ("AgencyKit/Sources/AgencyUI/PageScreen/PageCommentComposer.swift", "if let voice { VoiceControls(voice: voice) }", "and the mic of a page's comment"),
        ("AgencyKit/Sources/AgencyModel/Talk/Voice/VoiceInputStore.swift", "return settings.isSwitchedOff ? Ja.Talk.Voice.off : Ja.Talk.Voice.start", "with voice switched off the mic is named by what it does: it shows the settings"),
        ("AgencyKit/Sources/AgencyUI/Talk/VoiceControls.swift", "IconButton(name: .mic, word: voice.micWord)", "the mic is an icon button that says what it does now (start, stop, or the settings where voice is switched on)"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "try? await Task.sleep(for: .seconds(store.pollInterval))", "a conversation asks again soon while a reply is awaited and less often when quiet"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "await talk?.store.refresh()", "the store is read when the tab opens; without it `isAvailable` never turns true and nothing is offered"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "guard let talk, talk.store.isAvailable else { return nil }", "a card offers \"Talk to\" only once the node has let the owner read the agents"),
    ]

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("every line that connects the talk is in the app")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    /// What no source of the talk screens may hold: the screens read no Markdown of their own (a reply's simple Markdown is read by `SafeMarkdownView` alone). A string
    /// that is read as Markdown makes its own links (`LinkedText` is the one place that decides what is a link), and a key is looked up in the app's strings instead of shown as it is.
    static let forbidden = ["LocalizedStringKey", "AttributedString(markdown", "Text(.init(", "if let state = words.state { Text(state) }"]

    static func hasForbidden(_ code: String) -> [String] { forbidden.filter { code.contains($0) } }

    @Test("no source of the talk screens reads words as Markdown or as a localized key")
    func plainText() throws {
        let directory = Self.rootURL().appendingPathComponent("AgencyKit/Sources/AgencyUI/Talk")
        let files = try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil).filter { $0.pathExtension == "swift" }
        #expect(files.count >= 5, "the scan reads the talk screens")
        for file in files {
            let found = Self.hasForbidden(TicketsScreenGuardTests.code(try String(contentsOf: file, encoding: .utf8)))
            #expect(found.isEmpty, Comment(rawValue: "\(file.lastPathComponent) holds \(found)"))
        }
    }

    @Test("the scan of forbidden words sees them, and not a comment about them")
    func plainTextScanSees() {
        #expect(Self.hasForbidden(TicketsScreenGuardTests.code("Text(LocalizedStringKey(text))")) == ["LocalizedStringKey"])
        #expect(Self.hasForbidden(TicketsScreenGuardTests.code("let a = try AttributedString(markdown: text)")) == ["AttributedString(markdown"])
        #expect(Self.hasForbidden(TicketsScreenGuardTests.code("Text(.init(text))")) == ["Text(.init("])
        #expect(Self.hasForbidden(TicketsScreenGuardTests.code("if let state = words.state { Text(state) }")) == ["if let state = words.state { Text(state) }"], "a row shows the state by its mark alone")
        #expect(Self.hasForbidden(TicketsScreenGuardTests.code("// Text(LocalizedStringKey(text))\nText(verbatim: text)")).isEmpty)
    }

    @Test("the scan sees a file that misses a line, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        var without = complete
        without["Shared/Native/NativeSession.swift"] = complete["Shared/Native/NativeSession.swift"]?.replacingOccurrences(of: "await talk.refresh()", with: "")
        #expect(Self.missing(in: without).count == 1)
        var commented = complete
        commented["Shared/Shell/ShellScreen.swift"] = TicketsScreenGuardTests.code("// talk: talkKit")
        #expect(Self.missing(in: commented).count == Self.required.filter { $0.file == "Shared/Shell/ShellScreen.swift" }.count, "a comment is none of the lines of the file")
    }
}
