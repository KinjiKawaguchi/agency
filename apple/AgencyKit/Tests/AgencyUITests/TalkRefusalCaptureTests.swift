#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
import AgencyModel
import AgencyProtocol
import SwiftUI
import Testing
@testable import AgencyUI

/// The line under a message the node refused or let expire (agency#2211), drawn from made-up conversations, offscreen and never in an app: one message for each refusal, with its
/// next step where it has one. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks say that it is drawn and fits.
@MainActor
@Suite("Refusals of a message, rendered", .serialized)
struct TalkRefusalCaptureTests {
    private struct OneConversation: ConversationSource {
        let answer: ConversationAnswer
        func conversation(org: String, team: String, talkWith: String) async throws -> ConversationAnswer { answer }
    }

    private static let sentences = [
        "this device cannot write to agents: its key is not kept as this team takes", "this team takes no messages now", "only the owner of this team writes to its agents",
        "no agent of this team takes messages at that target", "the team's runtime refused the message: signature", "the team's node refused the message",
    ]

    private static func answer() -> ConversationAnswer {
        let refused = sentences.enumerated().map { index, said in
            #"{"kind":"message","id":"00112233445566778899aabbccdd\#(String(format: "%02x", index))","at":"2026-11-29T0\#(index + 1):00:00Z","text":"Message number \#(index + 1) to the agent","state":"refused","reason":"\#(said)"}"#
        }
        let expired = #"{"kind":"message","id":"ffeeddccbbaa99887766554433221100","at":"2026-11-29T09:30:00Z","text":"Stop the release, a message that is long enough to take more than one line on a phone","state":"expired"}"#
        let json = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","state":"working","readAt":"2026-11-29T12:00:00Z","isAwaitingReply":false,"entries":[\#((refused + [expired]).joined(separator: ","))]}"#
        return try! JSONDecoder().decode(ConversationAnswer.self, from: Data(json.utf8))
    }

    private func store(on device: Ja.Talk.Refusal.Device) async -> ConversationStore {
        let outbox = MessageOutbox(storage: MemoryMessageStorage(), submitter: Nobody())
        let store = ConversationStore(
            org: "acme", team: "app", talkWith: "lead", agentLabel: "Lead", source: OneConversation(answer: Self.answer()), outbox: outbox, drafts: MemoryTalkDrafts(), retry: .never,
            ownDevice: device
        )
        await store.refresh()
        return store
    }

    private struct Nobody: MessageSubmitter {
        func submit(_ message: SignedMessage, org: String, team: String) async throws -> MessageResult { throw NodeError.unreadable("offline") }
    }

    @Test("every refusal says its cause in one sentence, with the next step it has, on a phone and at a wide width, light and dark")
    func everyRefusal() async {
        let store = await store(on: .iPhone)
        let sentences = store.thread.compactMap { store.refusalLine(of: $0)?.sentence }
        #expect(sentences.count == 7 && Set(sentences).count == 7, "each of the seven messages has its own line")
        #expect(sentences.allSatisfy { !$0.replacingOccurrences(of: "iPhone", with: "").unicodeScalars.contains { $0.isASCII && $0.properties.isAlphabetic } }, "a line is in Japanese, with no word of the node's English")
        for scheme in [ColorScheme.light, .dark] {
            let view = ConversationThread(store: store, onSeeInOrg: {}, onSendAgain: { _ in }, onDiscard: { _ in }, onWriteAgain: { _ in }, onSeeAgents: {}, onHowToFix: {}).padding(Theme.gutter)
            let phone = Snapshot.capture("talk-refusals", view, scheme: scheme)
            #expect(!phone.png.isEmpty && phone.size.width == Snapshot.phoneWidth, "the refusals fit a phone")
            let wide = Snapshot.capture("talk-refusals", view, scheme: scheme, width: 720)
            #expect(!wide.png.isEmpty && wide.size.width == 720, "the refusals fit a wide window")
        }
    }

    @Test("beside the list the agents are not offered again: no step to see them")
    func besideTheList() async {
        let store = await store(on: .mac)
        let view = ConversationThread(store: store, onSeeInOrg: {}, onSendAgain: { _ in }, onDiscard: { _ in }, onWriteAgain: { _ in }).padding(Theme.gutter)
        let result = Snapshot.capture("talk-refusals-beside", view, width: 720)
        #expect(!result.png.isEmpty && result.size.width == 720)
    }
}
#endif
