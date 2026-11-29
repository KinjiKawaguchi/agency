import Foundation
import Testing

/// The talk with agents is made of stores and rules that `AgencyModel` tests, and of lines in SwiftUI and app files that no test here compiles: that the
/// stores are made for the home node's client, that the kept messages are sent while the app is in front and when it leaves, that a conversation sends
/// what is kept and due, and that what is kept for a home node goes when it is forgotten. A line that is missing leaves a message "Sending…" for good or a
/// draft on a phone that forgot the node, and nothing else fails, so the source is read here, as `TicketsScreenGuardTests` does.
@Suite("The app wires the talk with agents")
struct TalkWiringGuardTests {
    private static func read(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    /// What each file has to say, each with why.
    static let required: [(file: String, code: String, why: String)] = [
        ("Shared/Native/NativeSession.swift", "talk = TalkStore(source: client)", "the list reads the home node's client"),
        ("Shared/Native/NativeSession.swift", "messageOutbox = MessageOutbox(storage: FileMessageOutboxStorage(host: homeNode.host), submitter: client)", "the kept messages are in a file of the home node and go to its client"),
        ("Shared/Native/NativeSession.swift", "messageSigner = signer.map { DeviceMessageSigner(poster: client, signer: $0) }", "a message is signed with the same device key as a decision, and without one nothing is signed"),
        ("Shared/Native/NativeSession.swift", "await messageOutbox.signInRan()", "what waited for the sign-in goes when it ran"),
        ("Shared/Native/NativeSession.swift", "await talk.refresh()", "the list is read again after the sign-in"),
        ("Shared/Shell/ShellModel.swift", "await messages.flush()", "the kept messages are sent while the app is in front"),
        ("Shared/Shell/ShellModel.swift", "OutboxBackground.finish(decisions: session.desk.outbox, messages: session.messageOutbox)", "what is due is sent in the time the system gives when the app leaves, the decisions and the messages in one call"),
        ("Shared/Native/OutboxBackground.swift", "await messages.flush()", "the messages are sent in the time the system gives"),
        ("Shared/Native/OutboxBackground.swift", "BackgroundSending.earliest(decisions.retryAt, messages.retryAt)", "one later run is asked for, at the earlier of the two dates: a second request would replace the decisions' pending one"),
        ("Shared/Widget/BackgroundOutbox.swift", "BackgroundSending.runMessages(storage: messageStorage, submitter: client)", "the run the system wakes the app for sends the kept messages too"),
        ("Shared/Shell/ShellScreen.swift", "talk: talkKit", "the organization screen is given the talk"),
        ("Shared/HomeNodeStore.swift", "FileMessageOutboxStorage.forget(host: host)", "a forgotten node leaves no message on the phone"),
        ("Shared/HomeNodeStore.swift", "TalkDraftDefaults.forget(host: host)", "a forgotten node leaves no draft on the phone"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if let words = access.words", "a phone the node refuses gets the reason and no composer"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", ".keyboardShortcut(.return, modifiers: .command)", "Command-Return sends; a plain Return is a line feed, and is the Return that confirms a Japanese conversion"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "Button { Task { await store.send() } }", "the button sends"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "if let failure = store.sendFailure", "why a message was not kept is said"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", "store.textProblem?.composerWords", "why the words cannot be signed is said before anything is signed"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "Button(Ja.Desk.signInAgain, action: onSignInAgain)", "a conversation whose sign-in ended can run it again"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "await store.sendAgain(id)", "send again sends the same signed message"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "store.discard($0)", "discard lets go of the message"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "TalkAccess.resolve(agent, hasKey: kit.hasKey, deviceCustody: .hardware)", "the composer is by the key and the node's custody"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "if pending.canSendAgain { Button(Ja.Outbox.sendAgain) { onSendAgain?(pending.id) } }", "send again for a message that was tried"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationThread.swift", "if pending.canDiscard { Button(Ja.Outbox.discard, role: .destructive) { onDiscard?(pending.id) } }", "discard only for one refused for good"),
        ("AgencyKit/Sources/AgencyUI/Talk/TalkPage.swift", "Button { onOpen(TalkTarget(agent)) }", "a row opens its own agent's conversation"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "talk.store.agent(org: target.org, team: target.team, talkWith: target.talkWith)", "the conversation opened is the one tapped, never the first"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "onOpen: { conversations.append($0) }", "a row of the list opens"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "return talk.entry { conversations.append($0) }", "a card's button opens"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "OrgChartPage(store: orgChart, talk: talkEntry,", "the chart is given the talk"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "PeoplePage(store: people, talk: talkEntry,", "the participants are given the talk"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "talking: talk.flatMap { entry in selected.map { ChartTalking(entry: entry, org: $0) } }", "the chart of one org knows who it can talk to"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/PeopleChartView.swift", "TalkToButton(agentLabel: node.member.label) { talking.entry.open(target) }", "the button on an agent's card opens"),
        ("AgencyKit/Sources/AgencyUI/People/PeopleContent.swift", "talkTarget: talk?.target(org: section.team.view.org, team: section.team.view.team, talkWith: card.person.talkTarget)", "a participant's card is given its conversation"),
        ("AgencyKit/Sources/AgencyUI/People/PeopleContent.swift", "onTalk: talk?.open", "and what opening does"),
        ("AgencyKit/Sources/AgencyUI/People/ParticipantCardView.swift", "if let talkTarget, let onTalk { TalkToButton(agentLabel: card.person.label) { onTalk(talkTarget) }", "the participant's button is drawn only with a conversation, and opens it"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", ".disabled(store.isSigning)", "the field cannot be typed in while Face ID is asked: `send()` clears the draft once the message is kept, and words typed meanwhile would go with it"),
        ("AgencyKit/Sources/AgencyUI/Talk/Composer.swift", ".disabled(!store.canSend)", "the button sends only what `canSend` says"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "await outbox.flush() await store.refresh()", "a conversation sends what is kept and due before it reads, so that the thread says what the node holds after it"),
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

    @Test("the scan sees a file that misses a line, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        var without = complete
        without["Shared/Native/NativeSession.swift"] = complete["Shared/Native/NativeSession.swift"]?.replacingOccurrences(of: "await talk.refresh()", with: "")
        #expect(Self.missing(in: without).count == 1)
        var commented = complete
        commented["Shared/Shell/ShellScreen.swift"] = TicketsScreenGuardTests.code("// talk: talkKit")
        #expect(Self.missing(in: commented).count == 1)
    }
}
