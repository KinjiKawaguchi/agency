import Foundation
import Testing

@testable import AgencyAPI
@testable import AgencyModel

private final class ScriptedHistory: OrgHistorySource, @unchecked Sendable {
    private let lock = NSLock()
    private var _pages: [String: [Int?: Result<OrgHistoryAnswer, Error>]] = [:]
    private var _asked: [String] = []
    var asked: [String] { lock.withLock { _asked } }
    func set(_ org: String, after: Int? = nil, _ result: Result<OrgHistoryAnswer, Error>) { lock.withLock { _pages[org, default: [:]][after] = result } }
    func me() async throws -> Me { throw NodeError.http(status: 500, message: nil) }
    func orgHistory(org: String, after: Int?) async throws -> OrgHistoryAnswer {
        try lock.withLock { _asked.append("\(org):\(after.map(String.init) ?? "-")"); return try (_pages[org]?[after] ?? .failure(NodeError.http(status: 500, message: nil))).get() }
    }
}

@MainActor
@Suite("The change history of the orgs the viewer holds the root of")
struct OrgHistoryStoreTests {
    private func ref(_ id: String, isRoot: Bool = true) throws -> OrgRef {
        try JSONDecoder().decode(OrgRef.self, from: Data(#"{"id":"\#(id)","label":"Org \#(id)","isRoot":\#(isRoot),"teams":[]}"#.utf8))
    }

    private func page(_ versions: ClosedRange<Int>, more: Bool = false) -> OrgHistoryAnswer {
        OrgHistoryAnswer(entries: versions.map { HistoryEntry(version: $0, at: "2026-12-01T02:14:00Z", signature: .valid, changes: ["change \($0)"]) }, hasMore: more)
    }

    @Test("nothing is offered before the node has answered, and the row is offered once an org of the viewer's gives its versions")
    func offered() async throws {
        let source = ScriptedHistory()
        source.set("acme", .success(page(1...3)))
        let store = OrgHistoryStore(source: source)
        #expect(!store.isOffered)
        await store.refresh(orgs: [try ref("acme")])
        #expect(store.isOffered && store.readings.first?.whole?.latest == 3 && store.readings.first?.whole?.entries.map(\.version) == [1, 2, 3])
    }

    @Test("the pages are read one after the other until the node leaves none out, so that the newest version is the node's newest")
    func pages() async throws {
        let source = ScriptedHistory()
        source.set("acme", .success(page(1...2, more: true)))
        source.set("acme", after: 2, .success(page(3...4, more: true)))
        source.set("acme", after: 4, .success(page(5...5)))
        let store = OrgHistoryStore(source: source)
        await store.refresh(orgs: [try ref("acme")])
        #expect(source.asked == ["acme:-", "acme:2", "acme:4"])
        #expect(store.readings.first?.whole?.entries.map(\.version) == [1, 2, 3, 4, 5] && store.readings.first?.whole?.latest == 5)
        #expect(store.readings.first?.whole?.newestFirst.map(\.version) == [5, 4, 3, 2, 1], "the screen lists them newest first")
    }

    @Test("a node that says there is more and gives nothing new is not asked again")
    func endless() async throws {
        let stuck = ScriptedHistory()
        stuck.set("acme", .success(page(1...2, more: true)))
        stuck.set("acme", after: 2, .success(page(2...2, more: true)))
        let store = OrgHistoryStore(source: stuck)
        await store.refresh(orgs: [try ref("acme")])
        #expect(stuck.asked == ["acme:-", "acme:2"], "a page that ends where the last one did is the last") ; #expect(store.readings.first?.whole?.latest == 2)
    }

    @Test("an org whose root this node does not hold is not asked about, and one the node refuses or does not serve is left out with no word")
    func notTheViewers() async throws {
        let source = ScriptedHistory()
        source.set("mine", .success(page(1...1)))
        source.set("refused", .failure(NodeError.http(status: 403, message: nil)))
        source.set("absent", .failure(NodeError.http(status: 404, message: nil)))
        let store = OrgHistoryStore(source: source)
        await store.refresh(orgs: [try ref("other", isRoot: false), try ref("refused"), try ref("absent"), try ref("mine")])
        #expect(source.asked == ["refused:-", "absent:-", "mine:-"])
        #expect(store.readings.count == 1 && store.readings.first?.whole?.org == "mine")
    }

    @Test("a failed read is unreadable, and a later failed read keeps what was shown")
    func failures() async throws {
        let source = ScriptedHistory()
        source.set("acme", .failure(NodeError.http(status: 503, message: nil)))
        let store = OrgHistoryStore(source: source)
        await store.refresh(orgs: [try ref("acme")])
        #expect(store.isOffered && store.readings == [.unreadable(failures: [ReadFailure(why: OrgHistoryStore.noReason)])])
        source.set("acme", .success(page(1...2)))
        await store.refresh(orgs: [try ref("acme")])
        source.set("acme", .failure(NodeError.http(status: 503, message: nil)))
        await store.refresh(orgs: [try ref("acme")])
        #expect(store.readings.first?.whole?.latest == 2, "what is on screen stays")
    }

    @Test("the row says the newest version when one org is read, that it could not be read, and nothing while it has not been read or when there are several orgs")
    func rowValue() async throws {
        #expect(SettingsHistory(nil) == .unsaid)
        let source = ScriptedHistory()
        source.set("a", .success(page(1...32)))
        source.set("b", .success(page(1...5)))
        let store = OrgHistoryStore(source: source)
        #expect(SettingsHistory(store) == .unsaid)
        await store.refresh(orgs: [try ref("a")])
        #expect(SettingsHistory(store) == .newest(32) && SettingsHistory(store).text == "版 32")
        await store.refresh(orgs: [try ref("a"), try ref("b")])
        #expect(SettingsHistory(store) == .unsaid, "each org has its own newest")
        let failing = ScriptedHistory()
        failing.set("a", .failure(NodeError.http(status: 503, message: nil)))
        let broken = OrgHistoryStore(source: failing)
        await broken.refresh(orgs: [try ref("a")])
        #expect(SettingsHistory(broken) == .unreadable && SettingsHistory(broken).text == "読み込めません")
    }

    @Test("a version is read as the node wrote it: the signature check, a fork, the version its changes are counted from, and a version the node does not keep")
    func decoding() throws {
        let json = #"{"entries":[{"version":30,"isKept":false,"changes":[]},{"version":31,"at":"2026-11-30T16:33:00Z","signature":"notChecked","comparedWith":29,"changes":["a"],"isKept":true},{"version":32,"at":"2026-12-01T02:14:00Z","signature":"invalid","follows":false,"changes":["b","c"],"isKept":true,"unit":"u","note":"x"}],"more":true}"#
        let answer = try JSONDecoder().decode(OrgHistoryAnswer.self, from: Data(json.utf8))
        #expect(answer.hasMore && answer.entries.map(\.version) == [30, 31, 32])
        #expect(!answer.entries[0].isKept && answer.entries[0].at == nil)
        #expect(answer.entries[1].signature == .notChecked && answer.entries[1].comparedWith == 29)
        #expect(answer.entries[2].signature == .invalid && answer.entries[2].follows == false && answer.entries[2].changes == ["b", "c"])
        #expect(throws: DecodingError.self, "a signature word the app cannot name is not drawn as any of the three") {
            try JSONDecoder().decode(HistoryEntry.self, from: Data(#"{"version":1,"signature":"somethingNew","changes":[],"isKept":true}"#.utf8))
        }
        let ended = try JSONDecoder().decode(OrgHistoryAnswer.self, from: Data(#"{"entries":[]}"#.utf8))
        #expect(!ended.hasMore)
    }
}
