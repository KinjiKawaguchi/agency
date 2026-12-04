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

    /// What each file has to say, each with why.
    static let required: [(file: String, code: String, why: String)] = [
        ("Shared/Native/NativeSession.swift", "talk = TalkStore(source: client, searcher: client)", "the list reads the home node's client"),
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
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "Button { Task { await store.send() } }", "the button sends"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if let failure = store.sendFailure {", "why a message was not kept is said"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if let words = store.textProblem?.composerWords {", "why the words cannot be signed is said before anything is signed"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "Button(Ja.Desk.signInAgain, action: onSignInAgain)", "a conversation whose sign-in ended can run it again"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "await store.sendAgain(id)", "send again sends the same signed message"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "store.discard($0)", "discard lets go of the message"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "TalkAccess.resolve(agent, deviceCustody: kit.deviceCustody)", "the composer is by the key and the node's custody"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "Text(verbatim: text).font(.body).multilineTextAlignment(.leading)", "a reply is drawn as plain text: never read as Markdown, so that no link in it is drawn or tappable"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "case .item(.held(_, let at, _)): reply(at.date) { held }", "a held reply says in words that it was held"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "MessageRow( entry: entry, agent: store.label, line: store.stateLine(of: entry), isBusy: store.isSigning,", "the thread's buttons know that a message is being signed"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", ".buttonStyle(.bordered) .font(.subheadline) .disabled(isBusy)", "and wait for it: nothing is sent or put in the composer meanwhile"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "if pending.canSendAgain { Button(Ja.Outbox.sendAgain) { onSendAgain?(pending.id) } }", "send again for a message that was tried"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "if pending.canDiscard { Button(Ja.Outbox.discard, role: .destructive) { onDiscard?(pending.id) } }", "discard only for one refused for good"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "if isOwners { Theme.gaugeFrame.frame(width: 2) }", "the owner's own entries are marked by a rule at their left, with no bubble"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "if entry.hasProblem {", "a message the node refused or let expire is said in the warning colour with a rule"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "Icon(.lock, size: 16).foregroundStyle(Theme.warning)", "a held reply is drawn by the app with a lock, never by the agent's words"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "Face(label: store.label, kind: .agent, presence: store.presence, size: .large)", "the agent's face has the ring of the state its team gives, and none for a state it does not give"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "if store.hasAnswered { TalkContent(store: store, openTarget: openTarget, onOpen: onOpen) }", "the list is drawn once the node has answered, under a heading that stays while it is read"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "} else if !store.hasAnswered { TalkRowsLoading() }", "the shape of the rows, and nothing counted, while the node has not answered"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "Text(Ja.Talk.teamsMissing).font(.subheadline).wrapping()", "the sentence that says agents are missing wraps and is never cut"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "Text(Ja.Talk.missing(org: $0.org, team: $0.team))", "the teams that could not be read are named under the notice"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "if store.saysNobodyTakesMessages {", "\"no agent takes messages\" is said only when every team was read"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "let shown = search.shown(of: store.agents, by: filter)", "the rows are the model's: what the words and the teams leave"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "agents: store.agents, shown: shown, unread: TalkList.totalUnread(store.agents, unavailable: store.unavailable), filter: $filter, showsCounts: store.unavailable.isEmpty, isNodeSearch: search.isNodeSearch", "the numbers are left out while a team could not be read: its agents are not in the list, so they would be a floor that looks like the count"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "Face(label: agent.label, kind: .agent, presence: words.presence)", "a row's face has the ring of the state its team gives, and none for a state it does not give"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", ".accessibilityLabel(words.spoken)", "a screen reader says the name, team, state, a reply awaited and the last move, not the ring alone"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", ".reportsThreadEnd { store.setEndOnScreen($0) }", "the read mark waits for the end of the thread to be in view, not for the screen to be drawn"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "ThreadEndMarker()", "the end of the thread is what is measured: it comes after the thread and the messages kept here"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", ".onChange(of: scenePhase, initial: true) { _, phase in store.setInFront(phase == .active) }", "what is not in front is not read"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", ".task(id: filter.query) { await search.typed(filter.query) }", "the node is asked for the words as they stand, after a pause, and an older call is cancelled with the next key"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "TalkSearchLine(search: search, typed: filter.query)", "the search says that it is searching or why it failed, under the head"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkListHead.swift", "if showsCounts { counts }", "the head counts only when the list is whole"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "Button(action: onSeeInOrg) { Text(Ja.Talk.seeInOrg)", "the head links to the agent's place on the org screen, in the glossary's words"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "onSeeInOrg = kit.seeInOrg.map { open in { open(UnitRoute(org: agent.org, unit: agent.team)) } }", "the link names the unit of the agent's team in the agent's org, as the web's link does"),
        ("Shared/Shell/ShellScreen.swift", "if session.orgChart.hasUnits { seeInOrg = { router.openUnit(org: $0.org, unit: $0.unit) } }", "the link is offered only once the page of units is, and leads to the router's unit"),
        ("Shared/Shell/ShellScreen.swift", "seeInOrg: seeInOrg", "the talk is given the link"),
        ("Shared/Shell/ShellScreen.swift", "unitToOpen: Bindable(model.router).unitToOpen,", "the organization screen is given the unit it is asked to open on"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "UnitsPage(store: orgChart, tickets: tickets, talk: talkEntry, toOpen: $unitToOpen, onSignInAgain: onSignInAgain)", "the page of units takes the unit the link names"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "set: { unitToOpen = nil; page = $0 }", "the viewer's own choice of a page forgets a link that was not taken"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", ".notice(Theme.warning)", "an agent that is not running is a notice with a rule at its left, not a box"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "EntryDivider(isDashed: isKept)", "an entry kept on this device has a dashed line under it"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "Button { onOpen(TalkTarget(agent)) }", "a row opens its own agent's conversation"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "talk.store.agent(org: target.org, team: target.team, talkWith: target.talkWith)", "the conversation opened is the one tapped, never the first"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "list(open: nil) { conversations.append($0) }", "on a phone a row pushes the conversation over the list"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "TalkSplit(list: list(open: conversations.last) { conversations = [$0] }, pane: pane)", "beside the list a row replaces the open conversation, and the list marks the one that is open"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", ".navigationTitle(Ja.Talk.menu)", "the list is the root of the pushed conversations, so the back button of a conversation reads 会話, the entry's own name"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "geometry.size.width >= Theme.splitFrom", "whether the conversation stands beside the list is read from the layout pass, from the width the units share"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "conversation(of: target).id(target)", "a conversation chosen in its place starts with its own state, not the earlier one's"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", "} else if talk.store.hasAnswered && !talk.store.agents.isEmpty {", "the pane asks to choose a conversation only when the list has agents: not while it is read, not when it failed, not when nobody can be talked to"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "isOpen: TalkTarget(agent) == openTarget", "the row of the open conversation is marked, and none is when the filter leaves it out"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", ".accessibilityAddTraits(isOpen ? [.isButton, .isSelected] : .isButton)", "a screen reader hears that the row is the open one"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "return talk.entry { onOpenConversation(ConversationRoute(org: $0.org, team: $0.team, talkWith: $0.talkWith)) }", "a card's button shows the conversation in the talk entry"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkScreen.swift", ".task { await talk.store.refresh() }", "the list is read when the entry opens"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "OrgChartPage(store: orgChart, talk: talkEntry,", "the chart is given the talk"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "PeoplePage(store: people, talk: talkEntry,", "the participants are given the talk"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "talking: talk.flatMap { entry in org.map { ChartTalking(entry: entry, org: $0) } }", "the chart of one org, and of each org among all, knows who it can talk to"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/PeopleChartView.swift", "TalkToButton(agentLabel: node.member.label) { talking.entry.open(target) }", "the button on an agent's card opens"),
        ("AgencyKit/Sources/AgencyUI/People/PeopleContent.swift", "talkTarget: talk?.target(org: section.team.view.org, team: section.team.view.team, talkWith: card.person.talkTarget)", "a participant's card is given its conversation"),
        ("AgencyKit/Sources/AgencyUI/People/PeopleContent.swift", "onTalk: talk?.open", "and what opening does"),
        ("AgencyKit/Sources/AgencyUI/People/ParticipantCardView.swift", "if let talkTarget, let onTalk { TalkToButton(agentLabel: card.person.label) { onTalk(talkTarget) }", "the participant's button is drawn only with a conversation, and opens it"),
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
        ("Shared/Native/SettingsEntry.swift", "case .voice: voiceScreen", "which the settings have a screen for"),
        ("Shared/Native/SettingsEntry.swift", "Toggle(Ja.Settings.Voice.use, isOn: Binding(get: { voice.isOn }, set: { voice.setOn($0) }))", "where voice is switched on and off"),
        ("Shared/Native/SettingsEntry.swift", "if isAgreed {", "and where the agreement to send the audio to the servers is asked for and said"),
        ("AgencyKit/Sources/AgencyModel/Talk/Voice/VoiceInputStore.swift", "return settings.isOn ? Ja.Talk.Voice.start : Ja.Talk.Voice.off", "with voice off the mic is named by what it does: it shows the settings"),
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

    /// What no source of the talk screens may hold: a reply is the agent's own words, shown as plain text. A string that is read as Markdown draws a link
    /// in it and makes it tappable, and a key is looked up in the app's strings instead of shown as it is.
    static let forbidden = ["LocalizedStringKey", "AttributedString(markdown", "Text(.init("]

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
