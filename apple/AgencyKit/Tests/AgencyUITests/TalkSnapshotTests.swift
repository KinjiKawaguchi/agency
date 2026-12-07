#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import SwiftUI
import Testing
@testable import AgencyUI

/// The talk with agents drawn at phone width: the list, a conversation with its messages and the ones kept on the device, the composer, and the button on
/// an agent's card. The rule checked is the owner's: nothing is wider than the screen. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Talk renderings", .serialized)
struct TalkSnapshotTests {
    private let width = Snapshot.phoneWidth

    private func expectFits(_ result: Snapshot.Result, _ name: String, screenWidth: CGFloat? = nil, sourceLocation: SourceLocation = #_sourceLocation) {
        let screen = screenWidth ?? width
        #expect(!result.png.isEmpty, "\(name) was not drawn", sourceLocation: sourceLocation)
        #expect(result.size.width == screen, "\(name) is \(result.size.width) points wide, the screen is \(screen)", sourceLocation: sourceLocation)
        #expect(result.size.height > 40, sourceLocation: sourceLocation)
    }

    // MARK: Made-up nodes

    private static let listJSON = #"""
    {"agents":[
      {"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","state":"working","orgAgent":"dev-lead","last":{"at":"2026-11-29T12:00:00Z","kind":"reply"},"isAwaitingReply":false,"takesCustody":["hardware"]},
      {"org":"acme","team":"app","teamLabel":"App","talkWith":"swe-1","label":"来年度のクラウド基盤をマネージドサービスへ全面的に移行する担当","state":"away","last":{"at":"2026-11-28T09:30:00Z","kind":"message"},"isAwaitingReply":true,"takesCustody":["hardware"]},
      {"org":"acme","team":"web","teamLabel":"Web","talkWith":"qa","label":"QA","isAwaitingReply":false,"takesCustody":[]}
    ],"unavailable":[{"org":"acme","team":"docs"}]}
    """#

    private static let conversationJSON = #"""
    {"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","state":"away","readAt":"2026-11-29T12:05:00Z","isAwaitingReply":true,"entries":[
      {"kind":"message","id":"m-1","at":"2026-11-27T09:00:00Z","text":"Where are we on the sign-in page?","state":"delivered"},
      {"kind":"reply","id":"r-1","at":"2026-11-27T09:02:00Z","text":"Two of three screens are done.\nThe last one waits for the design.","inReplyTo":["m-1"]},
      {"kind":"message","id":"m-2","at":"2026-11-29T11:00:00Z","text":"Can you start the third one now?","state":"queued"},
      {"kind":"held","id":"r-2","at":"2026-11-29T11:30:00Z","inReplyTo":["m-2"]},
      {"kind":"reply","id":"r-3","at":"2026-11-29T11:35:00Z","text":"The third screen is started.","inReplyTo":["m-2"],"isWrittenAgain":true},
      {"kind":"message","id":"m-3","at":"2026-11-29T11:40:00Z","text":"Please check the build.","state":"refused","reason":"only the owner writes"}
    ]}
    """#

    private struct ListSource: TalkSource {
        let list: ConversationList
        func me() async throws -> Me {
            try JSONDecoder().decode(Me.self, from: Data(#"{"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[]}"#.utf8))
        }
        func about() async throws -> About { About(capabilities: ["agentMessages"]) }
        func conversations() async throws -> ConversationList { list }
        func markConversationRead(org: String, team: String, talkWith: String, through entry: String) async throws -> ReadMarked { throw NodeError.http(status: 404, message: nil) }
    }

    /// A node whose list cannot be read: the network is down, or the sign-in has ended.
    private struct CannotRead: TalkSource {
        let error: NodeError
        func me() async throws -> Me { throw error }
        func about() async throws -> About { throw error }
        func conversations() async throws -> ConversationList { throw error }
        func markConversationRead(org: String, team: String, talkWith: String, through entry: String) async throws -> ReadMarked { throw NodeError.http(status: 404, message: nil) }
    }

    private struct OneConversation: ConversationSource {
        let answer: ConversationAnswer
        func conversation(org: String, team: String, talkWith: String) async throws -> ConversationAnswer { answer }
    }

    private struct Nobody: MessageSubmitter {
        func submit(_ message: SignedMessage, org: String, team: String) async throws -> MessageResult { throw NodeError.unreadable("offline") }
    }

    private func decode<T: Decodable>(_ type: T.Type, _ json: String) -> T { try! JSONDecoder().decode(type, from: Data(json.utf8)) }

    private func list() -> ConversationList { decode(ConversationList.self, Self.listJSON) }

    private func pending(_ id: String, _ text: String, failure: (reason: String, isFinal: Bool)? = nil) -> PendingMessage {
        let body = MessageBody(id: id, org: "acme", team: "app", to: "lead", text: text, account: "alice", at: "2026-11-29T11:50:00Z")
        var kept = PendingMessage(signed: SignedMessage(message: body, signer: "d-1", signature: "c2ln"), agentLabel: "Lead", createdAt: Date(timeIntervalSince1970: 1_795_953_000))
        if let failure { kept.recordFailure(reason: failure.reason, isFinal: failure.isFinal, retryAt: failure.isFinal ? nil : Date().addingTimeInterval(90)) }
        return kept
    }

    /// - Parameter running: the agent is working, as the list beside it says; otherwise it is away, which the conversation says with a notice.
    /// - Parameter writtenAgain: the node says that the last reply was written again after a held one; otherwise it does not say so.
    private func conversation(keeping kept: [PendingMessage] = [], draft: String = "", running: Bool = false, writtenAgain: Bool = true) async throws -> ConversationStore {
        var json = running ? Self.conversationJSON.replacingOccurrences(of: #""state":"away","readAt""#, with: #""state":"working","readAt""#) : Self.conversationJSON
        if !writtenAgain { json = json.replacingOccurrences(of: #","isWrittenAgain":true"#, with: "") }
        #expect(!running || json != Self.conversationJSON, "the fixture says the agent is away, so there is a state to change")
        #expect(writtenAgain || !json.contains("isWrittenAgain"), "the fixture says a reply was written again, so there is a flag to take out")
        let outbox = MessageOutbox(storage: MemoryMessageStorage(), submitter: Nobody())
        for message in kept { try outbox.keep(message) }
        let store = ConversationStore(
            org: "acme", team: "app", talkWith: "lead", agentLabel: "Lead", source: OneConversation(answer: decode(ConversationAnswer.self, json)),
            outbox: outbox, drafts: MemoryTalkDrafts(), retry: .never
        )
        await store.refresh()
        store.draft = draft
        return store
    }

    // MARK: The list

    @Test("the list: a name that is long, a team that was not read, an agent with no state, one awaiting a reply")
    func theList() async {
        let store = TalkStore(source: ListSource(list: list()), retry: .never)
        await store.refresh()
        for scheme in [ColorScheme.light, .dark] {
            let view = TalkContent(store: store, onOpen: { _ in })
            expectFits(Snapshot.capture("talk-list", view, scheme: scheme), "the list")
        }
    }

    @Test("the list when every team was read: the numbers are at the head; with a team chosen, or words that match nobody, the chips and the words say so")
    func theListRead() async {
        let read = decode(ConversationList.self, Self.listJSON.replacingOccurrences(of: #","unavailable":[{"org":"acme","team":"docs"}]"#, with: #","unavailable":[]"#))
        let store = TalkStore(source: ListSource(list: read), retry: .never)
        await store.refresh()
        #expect(store.unavailable.isEmpty && store.agents.count == 3)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("talk-list-read", TalkContent(store: store, onOpen: { _ in }), scheme: scheme), "the list with its numbers")
            expectFits(Snapshot.capture("talk-list-team", TalkContent(store: store, onOpen: { _ in }, filter: TalkListFilter(teams: ["acme/web"])), scheme: scheme), "the list of one team")
            expectFits(Snapshot.capture("talk-list-no-match", TalkContent(store: store, onOpen: { _ in }, filter: TalkListFilter(query: "zzz")), scheme: scheme), "the list no word matches")
        }
        expectFits(Snapshot.capture("talk-list-loading", VStack(alignment: .leading) { Text(Ja.Talk.title); TalkRowsLoading() }), "the bars of the rows while they are read")
    }

    @Test("the list when every team was read and the node counts the replies not read: the chat icon with its dot and the total sit between the agents and the waiting")
    func theListWithNewReplies() async {
        var json = Self.listJSON.replacingOccurrences(of: #","unavailable":[{"org":"acme","team":"docs"}]"#, with: #","unavailable":[]"#)
        for (target, count) in [("lead", 2), ("swe-1", 1), ("qa", 0)] {
            json = json.replacingOccurrences(of: #""talkWith":"\#(target)","#, with: #""unread":\#(count),"talkWith":"\#(target)","#)
        }
        let store = TalkStore(source: ListSource(list: decode(ConversationList.self, json)), retry: .never)
        await store.refresh()
        #expect(TalkList.totalUnread(store.agents, unavailable: store.unavailable) == 3)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("talk-list-new-replies", TalkContent(store: store, onOpen: { _ in }), scheme: scheme), "the list with the new replies counted")
        }
    }

    @Test("the list that could not be read says so with a way to try again, the sign-in that ended with the way to sign in again, and the rows are bars while it is read, in both schemes")
    func theListThatCannotBeRead() async {
        let down = TalkStore(source: CannotRead(error: .unreadable("offline")), retry: .never)
        let signedOut = TalkStore(source: CannotRead(error: .sessionExpired), retry: .never)
        await down.refresh()
        await signedOut.refresh()
        #expect(!down.hasRead && !down.needsSignIn && signedOut.needsSignIn)
        for scheme in [ColorScheme.light, .dark] {
            for (name, store) in [("talk-list-failed", down), ("talk-list-signed-out", signedOut)] {
                let view = VStack(alignment: .leading, spacing: Theme.spacing) { Text(Ja.Talk.title).font(.title3.weight(.semibold)); TalkBanner(store: store, onSignInAgain: {}) }
                expectFits(Snapshot.capture(name, view, scheme: scheme), name)
            }
            let reading = VStack(alignment: .leading, spacing: Theme.spacing) { Text(Ja.Talk.title).font(.title3.weight(.semibold)); TalkRowsLoading() }
            expectFits(Snapshot.capture("talk-list-loading", reading.frame(maxWidth: .infinity, alignment: .leading), scheme: scheme), "the bars of the rows")
        }
    }

    @Test("beside a conversation from the width the units share: the list at the left with the open row marked, and the pane that asks to choose while none is open")
    func besideTheList() async throws {
        let store = TalkStore(source: ListSource(list: list()), retry: .never)
        await store.refresh()
        // The list says Lead is working, so the pane beside it does too.
        let ready = try await conversation(running: true)
        let kit = TalkKit(store: store, outbox: MessageOutbox(storage: MemoryMessageStorage(), submitter: Nobody()), deviceCustody: nil) { _ in ready }
        let lead = TalkTarget(org: "acme", team: "app", talkWith: "lead")
        for scheme in [ColorScheme.light, .dark] {
            let cases: [(String, [TalkTarget])] = [("talk-wide", [lead]), ("talk-wide-choose", [])]
            for (name, opened) in cases {
                let screen = TalkScreen(talk: kit, openConversation: .constant(nil), opened: opened, onSignInAgain: {}).frame(height: 640)
                // The screen scrolls, and a scrolling view is not drawn offscreen: it is drawn to be measured, and its parts are drawn below.
                let drawn = Snapshot.render(screen, scheme: scheme, width: 800)
                #expect(!drawn.png.isEmpty && drawn.size.width == 800, "\(name) is \(drawn.size.width) points wide, the window is 800")
                #expect(drawn.size.height > 400, "\(name) has a pane beside the list")
            }
            let rows = TalkContent(store: store, openTarget: lead, onOpen: { _ in }).padding(Theme.gutter)
            // The composer is a text view of the system, which is not drawn offscreen, so the pane is the thread alone.
            let thread = ConversationThread(store: ready, onSeeInOrg: {}, onSendAgain: { _ in }, onDiscard: { _ in }).padding(Theme.gutter)
            let open = Snapshot.capture("talk-wide", TalkSplit(list: rows, pane: thread).frame(height: 900), scheme: scheme, width: 800)
            let none = Snapshot.capture("talk-wide-choose", TalkSplit(list: rows, pane: TalkChoosePrompt()).frame(height: 420), scheme: scheme, width: 800)
            #expect(open.size.width == 800 && none.size.width == 800, "the two halves fit the window")
        }
    }

    @Test("a list of nobody says that no agent takes messages, and an unread team stops it saying so")
    func nobody() async {
        let empty = TalkStore(source: ListSource(list: ConversationList(agents: [], unavailable: [])), retry: .never)
        await empty.refresh()
        #expect(empty.saysNobodyTakesMessages)
        expectFits(Snapshot.capture("talk-list-empty", TalkContent(store: empty, onOpen: { _ in })), "the empty list")
        let unread = TalkStore(source: ListSource(list: ConversationList(agents: [], unavailable: [UnreadTeam(org: "acme", team: "docs")])), retry: .never)
        await unread.refresh()
        #expect(!unread.saysNobodyTakesMessages)
    }

    // MARK: A conversation

    @Test("a conversation: the owner's messages with where each stands, a reply, a held one, and what is kept on the device")
    func theThread() async throws {
        let kept = [
            pending("k-1", "Sending now"),
            pending("k-2", "Tried and failed, tries again", failure: ("the node is not reachable", false)),
            pending("k-3", "Refused for good", failure: ("the key is not accepted", true)),
        ]
        let store = try await conversation(keeping: kept)
        for scheme in [ColorScheme.light, .dark] {
            let view = VStack(alignment: .leading, spacing: 0) {
                ConversationThread(store: store, onSeeInOrg: {}, onSendAgain: { _ in }, onDiscard: { _ in })
                Composer(store: store, access: .allowed)
            }
            expectFits(Snapshot.capture("talk-conversation", view, scheme: scheme), "the conversation")
        }
        let wide = ConversationThread(store: store, onSeeInOrg: {}, onSendAgain: { _ in }, onDiscard: { _ in })
        expectFits(Snapshot.capture("talk-conversation", wide, width: 720), "the conversation at the width of an iPad or a Mac window", screenWidth: 720)
        let lines = store.thread.compactMap { store.stateLine(of: $0) }
        #expect(lines.contains(Ja.Talk.Message.queuedAway("Lead")) && store.thread.contains { store.refusalLine(of: $0) != nil })
        #expect(lines.contains(Ja.Talk.Kept.sending) && lines.contains(Ja.Talk.Kept.failed("the key is not accepted")))
    }

    @Test("the note of a reply written again stays on the head line while it fits and goes under the head, whole, when it does not; no other row has it")
    func theNoteOfAReplyWrittenAgain() async throws {
        let with = try await conversation(writtenAgain: true)
        let without = try await conversation(writtenAgain: false)
        func height(_ store: ConversationStore, width: CGFloat, name: String) -> CGFloat {
            let thread = ConversationThread(store: store, onSeeInOrg: {}, onSendAgain: { _ in }, onDiscard: { _ in })
            let drawn = Snapshot.capture("talk-written-again-\(name)", thread, width: width)
            expectFits(drawn, "the thread at \(Int(width))", screenWidth: width)
            return drawn.size.height
        }
        #expect(height(with, width: 720, name: "with") == height(without, width: 720, name: "without"), "wide: the note is on the head line and adds no line")
        let lineOfACaption: CGFloat = 12
        #expect(height(with, width: 300, name: "with") - height(without, width: 300, name: "without") >= lineOfACaption, "narrow: the note takes a line of its own under the head")
        #expect(with.thread.filter { if case .item(.reply(let reply)) = $0.content { reply.isWrittenAgain } else { false } }.map(\.id) == ["r-3"], "only the reply the node says was written again")
    }

    /// A conversation of `pairs` messages each answered, a day apart, so that the thread is longer than the eight entries that show at first.
    private func longConversation(pairs: Int) async throws -> ConversationStore {
        let entries = (1...pairs).flatMap { number -> [String] in
            let day = String(format: "%02d", number)
            return [
                #"{"kind":"message","id":"m-\#(number)","at":"2026-11-\#(day)T09:00:00Z","text":"Question \#(number)","state":"delivered"}"#,
                #"{"kind":"reply","id":"r-\#(number)","at":"2026-11-\#(day)T09:05:00Z","text":"Answer \#(number)","inReplyTo":["m-\#(number)"]}"#,
            ]
        }
        let json = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","state":"working","readAt":"2026-11-27T09:00:00Z","isAwaitingReply":false,"entries":["#
            + entries.joined(separator: ",") + "]}"
        let store = ConversationStore(
            org: "acme", team: "app", talkWith: "lead", agentLabel: "Lead", source: OneConversation(answer: decode(ConversationAnswer.self, json)),
            outbox: MessageOutbox(storage: MemoryMessageStorage(), submitter: Nobody()), drafts: MemoryTalkDrafts(), retry: .never
        )
        await store.refresh()
        return store
    }

    @Test("a long conversation shows its newest eight with the way to the earlier ones, and all of it once they are asked for, on a phone, an iPad and a Mac window")
    func theLongThread() async throws {
        let store = try await longConversation(pairs: 10)
        #expect(store.thread.count == 20 && store.hiddenCount == 12 && store.shownThread.count == ConversationStore.shownAtFirst, "twenty entries, the newest eight shown")
        for (name, device) in [("phone", Snapshot.phoneWidth), ("ipad", 820), ("mac", 640)] {
            for scheme in [ColorScheme.light, .dark] {
                let view = VStack(alignment: .leading, spacing: 0) {
                    ConversationThread(store: store, onSeeInOrg: {}, onSendAgain: { _ in }, onDiscard: { _ in })
                    Composer(store: store, access: .allowed)
                }
                let folded = Snapshot.capture("talk-long-folded-\(name)", view, scheme: scheme, width: device)
                #expect(!folded.png.isEmpty && folded.size.width == device, "the folded thread is \(folded.size.width) points wide on the \(name), the window is \(device)")
            }
        }
        let foldedHeight = Snapshot.render(ConversationThread(store: store, onSeeInOrg: {}, onSendAgain: { _ in }, onDiscard: { _ in })).size.height
        store.showAll()
        #expect(store.hiddenCount == 0 && store.shownThread.count == 20)
        let openHeight = Snapshot.render(ConversationThread(store: store, onSeeInOrg: {}, onSendAgain: { _ in }, onDiscard: { _ in })).size.height
        #expect(openHeight > foldedHeight, "asking for the earlier entries draws them (\(foldedHeight) points folded, \(openHeight) open)")
    }

    @Test("the composer says why words cannot be sent, and why none can be written")
    func theComposer() async throws {
        let hidden = try await conversation(draft: "hello\u{202E}")
        expectFits(Snapshot.capture("talk-composer-hidden", Composer(store: hidden, access: .allowed)), "the composer with hidden characters")
        #expect(hidden.textProblem?.composerWords == Ja.Talk.Composer.hidden && !hidden.canSend)
        let off = try await conversation()
        for access in [TalkAccess.off, .notFromThisDevice, .noKey] {
            expectFits(Snapshot.capture("talk-composer-\(access)", Composer(store: off, access: access)), "the composer when \(access)")
        }
    }

    // MARK: The button on a card

    @Test("only an agent the list names as the org's agent has \"Talk to\", and only where they sit")
    func cardButton() {
        let agents = list().agents
        let entry = TalkEntry(agents: agents, open: { _ in })
        #expect(entry.target(orgAgent: "dev-lead", in: "acme") == TalkTarget(org: "acme", team: "app", talkWith: "lead"))
        #expect(entry.target(orgAgent: "dev-lead", in: "other") == nil, "another org's agent of the same name is not this one")
        #expect(entry.target(orgAgent: "app-lead", in: "acme") == nil, "no entry in the list, no button")
        #expect(entry.target(org: "acme", team: "app", talkWith: "swe-1") == TalkTarget(org: "acme", team: "app", talkWith: "swe-1"))
        #expect(entry.target(org: "acme", team: "web", talkWith: "swe-1") == nil && entry.target(org: "acme", team: "app", talkWith: nil) == nil)
    }
}
#endif
