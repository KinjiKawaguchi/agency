#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The talk list with the node's search and the new replies, at phone width: its states are loading, searching, the rows with their hits and counts, no match, a failed search
/// that keeps the last list, and a node without the search. The rule checked is the owner's: nothing is wider than the screen.
@MainActor
@Suite("Talk search renderings", .serialized)
struct TalkSearchSnapshotTests {
    private let width = Snapshot.phoneWidth

    private func expectFits(_ result: Snapshot.Result, _ name: String, sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(!result.png.isEmpty, "\(name) was not drawn", sourceLocation: sourceLocation)
        #expect(result.size.width == width, "\(name) is \(result.size.width) points wide, the screen is \(width)", sourceLocation: sourceLocation)
    }

    nonisolated private static let listJSON = #"""
    {"agents":[
      {"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","state":"working","last":{"at":"2026-11-29T12:00:00Z","kind":"reply"},"isAwaitingReply":false,"unread":3,"takesCustody":["hardware"]},
      {"org":"acme","team":"app","teamLabel":"App","talkWith":"swe-1","label":"来年度のクラウド基盤をマネージドサービスへ全面的に移行する担当","last":{"at":"2026-11-28T09:30:00Z","kind":"message"},"isAwaitingReply":true,"unread":120,"takesCustody":["hardware"]},
      {"org":"acme","team":"web","teamLabel":"Web","talkWith":"qa","label":"QA","isAwaitingReply":false,"unread":0,"takesCustody":[]}
    ],"unavailable":[]}
    """#

    nonisolated private static let foundJSON = #"""
    {"agents":[
      {"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"unread":3,"hit":{"id":"e-4","at":"2026-11-29T12:00:00Z","kind":"reply","text":"…the deploy failed on the second step, so I stopped and kept the build…"}},
      {"org":"acme","team":"app","teamLabel":"App","talkWith":"swe-1","label":"SWE 1","isAwaitingReply":false,"hit":{"id":"e-9","at":"2026-11-28T09:30:00Z","kind":"message","text":"長い行のあとにつづく、デプロイの手順を書いた一行をここに置きます。とても長いので、二行までで切れます。さらに続きます。"}}
    ],"unavailable":[]}
    """#

    private enum Mode { case found, searching, failed, none, plain }

    private struct Node: TalkSource, TalkSearching {
        let list: ConversationList
        let mode: Mode
        let capabilities: [String]
        func me() async throws -> Me {
            try JSONDecoder().decode(Me.self, from: Data(#"{"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[]}"#.utf8))
        }
        func about() async throws -> About { About(capabilities: capabilities) }
        func conversations() async throws -> ConversationList { list }
        func markConversationRead(org: String, team: String, talkWith: String, through entry: String) async throws -> ReadMarked { ReadMarked(unread: 0) }
        func searchConversations(_ words: String) async throws -> ConversationList {
            switch mode {
            case .found: try JSONDecoder().decode(ConversationList.self, from: Data(TalkSearchSnapshotTests.foundJSON.utf8))
            case .none: ConversationList(agents: [], unavailable: [])
            case .failed: throw NodeError.http(status: 502, message: nil)
            case .searching: try await Task.sleep(for: .seconds(3600)) ; throw CancellationError()
            case .plain: throw NodeError.http(status: 404, message: nil)
            }
        }
    }

    private func store(_ mode: Mode, capabilities: [String] = ["agentMessages", "conversationSearch", "conversationUnread"]) async -> TalkStore {
        let list = try! JSONDecoder().decode(ConversationList.self, from: Data(Self.listJSON.utf8))
        let node = Node(list: list, mode: mode, capabilities: capabilities)
        let store = TalkStore(source: node, search: node, searchPause: {}, retry: .never)
        await store.refresh()
        return store
    }

    private func content(_ store: TalkStore, typed: String) async -> TalkContent {
        store.search.update(typed: typed, isOffered: store.offersSearch)
        for _ in 0..<50 where store.search.state == .searching { await Task.yield() }
        return TalkContent(store: store, onOpen: { _ in }, filter: TalkListFilter(query: typed))
    }

    @Test("the list with its new replies in the rows, and the rows a search found, each with the words that matched", arguments: [ColorScheme.light, .dark])
    func rows(scheme: ColorScheme) async {
        let plain = await store(.found)
        expectFits(Snapshot.capture("talk-search-unread-rows", TalkContent(store: plain, onOpen: { _ in }), scheme: scheme), "rows with new replies")
        let found = await store(.found)
        expectFits(Snapshot.capture("talk-search-found", await content(found, typed: "deploy"), scheme: scheme), "found")
        #expect(found.search.state != .searching && found.search.state != .off)
    }

    @Test("a search that has not answered, one that found nobody, and one that failed with the list as it was")
    func states() async {
        let searching = await store(.searching)
        searching.search.update(typed: "deploy", isOffered: true)
        expectFits(Snapshot.capture("talk-search-searching", TalkContent(store: searching, onOpen: { _ in }, filter: TalkListFilter(query: "deploy"))), "searching")
        let none = await store(.none)
        expectFits(Snapshot.capture("talk-search-none", await content(none, typed: "zzz")), "no match")
        let failed = await store(.failed)
        expectFits(Snapshot.capture("talk-search-failed", await content(failed, typed: "deploy")), "failed")
    }

    @Test("a node that does not list the search keeps the names-and-teams field, and none is asked")
    func withoutTheCapability() async {
        let plain = await store(.plain, capabilities: ["agentMessages"])
        #expect(!plain.offersSearch)
        expectFits(Snapshot.capture("talk-search-off", await content(plain, typed: "lead")), "without the search")
        #expect(plain.search.state == .off)
    }
}
#endif
