import Foundation
import Testing

@testable import AgencyAPI
@testable import AgencyModel

private final class ScriptedMe: OrgRecoveryKeysSource, @unchecked Sendable {
    private let lock = NSLock()
    private var answer: Result<Me, Error> = .failure(NodeError.http(status: 500, message: nil))
    func set(_ next: Result<Me, Error>) { lock.withLock { answer = next } }
    func me() async throws -> Me { try lock.withLock { answer }.get() }
}

/// The recovery key row says whether each org this node holds the root key of has a recovery key, from the node's answer about the viewer. No test here sends anything: it
/// decodes fixed answers and reads them.
@MainActor
@Suite("The recovery key of the orgs the viewer holds the root of")
struct OrgRecoveryKeyTests {
    private func org(_ id: String, isRoot: Bool = true, key: String? = nil) -> String {
        #"{"id":"\#(id)","label":"Org \#(id)","isRoot":\#(isRoot),"teams":[]\#(key.map { #","recoveryKey":\#($0)"# } ?? "")}"#
    }

    private func me(_ orgs: [String]) throws -> Me {
        try JSONDecoder().decode(Me.self, from: Data(#"{"account":{"id":"alice","label":"Alice","fingerprint":"fp"},"orgs":[\#(orgs.joined(separator: ","))],"funding":[]}"#.utf8))
    }

    private func orgs(_ list: [String]) throws -> [OrgRef] { try me(list).orgs }

    // MARK: What the node says

    @Test("a made key, a key that is not made, and the time the key was made")
    func wire() throws {
        let made = try #require(try orgs([org("acme", key: #"{"isSet":true,"madeAt":"2026-12-03T12:00:00Z"}"#)]).first?.recoveryKey)
        #expect(made.state == .made && made.madeAt?.text == "2026-12-03T12:00:00Z")
        let notMade = try #require(try orgs([org("acme", key: #"{"isSet":false,"madeAt":"2026-12-03T12:00:00Z"}"#)]).first?.recoveryKey)
        #expect(notMade.state == .notMade && notMade.madeAt == nil, "a time is kept only for a key that is made")
        #expect(try orgs([org("acme", key: #"{"isSet":true,"madeAt":"not a time"}"#)]).first?.recoveryKey?.madeAt == nil)
    }

    @Test("an answer that is not { isSet: boolean } is a node that did not say, and does not take the rest of the answer away")
    func notSaid() throws {
        for odd in [#""yes""#, "7", "[]", "{}", #"{"isSet":"yes"}"#, #"{"isSet":null}"#, #"{"isSet":1}"#] {
            let read = try orgs([org("acme", key: odd), org("beta")])
            #expect(read.count == 2, Comment(rawValue: odd))
            #expect(read.first?.recoveryKey?.state == .notKnown, Comment(rawValue: odd))
        }
        #expect(try orgs([org("acme")]).first?.recoveryKey == nil, "an older node leaves it out")
        #expect(try orgs([org("acme", key: "null")]).first?.recoveryKey == nil)
    }

    // MARK: What is said

    @Test("only the orgs whose root key the node holds are listed, in the node's order, and one the node did not say for is not known, which is not none")
    func listed() throws {
        let keys = OrgRecoveryKey.of(try orgs([
            org("beta", key: #"{"isSet":true}"#), org("member", isRoot: false, key: #"{"isSet":false}"#), org("acme"), org("gamma", key: #"{"isSet":false}"#),
        ]))
        #expect(keys.map(\.org) == ["beta", "acme", "gamma"])
        #expect(keys.map(\.state) == [.made, .notKnown, .notMade])
        #expect(keys.first?.orgLabel == "Org beta")
    }

    @Test("the row says the worst of several orgs: not made, then not known, then made")
    func worst() {
        func keys(_ states: [RecoveryKeyState.State]) -> [OrgRecoveryKey] { states.enumerated().map { OrgRecoveryKey(org: "o\($0.offset)", orgLabel: "O", state: $0.element) } }
        #expect(OrgRecoveryKey.worst(of: keys([.made, .notMade, .notKnown])) == .notMade)
        #expect(OrgRecoveryKey.worst(of: keys([.made, .notKnown])) == .notKnown)
        #expect(OrgRecoveryKey.worst(of: keys([.made, .made])) == .made)
        #expect(OrgRecoveryKey.worst(of: []) == nil)
    }

    @Test("the command makes the key, or replaces the one that is there, for an id the node would have made; any other id is never put into a command")
    func command() {
        func key(_ id: String, _ state: RecoveryKeyState.State) -> OrgRecoveryKey { OrgRecoveryKey(org: id, orgLabel: "L", state: state) }
        #expect(key("acme", .notMade).command == "agency root-recovery --org acme")
        #expect(key("acme", .notKnown).command == "agency root-recovery --org acme")
        #expect(key("acme", .made).command == "agency root-recovery --org acme --replace")
        #expect(key("a-1", .made).command == "agency root-recovery --org a-1 --replace")
        #expect(key(String(repeating: "a", count: 40), .notMade).command.hasSuffix(String(repeating: "a", count: 40)))
        for bad in ["acme; rm -rf", "-x", "", "Acme", "a b", "a/b", String(repeating: "a", count: 41), "é", "a\nb"] {
            #expect(key(bad, .made).command == "agency root-recovery", Comment(rawValue: bad))
        }
    }

    @Test("a made key says when it was made when the node said, and a key that is not made or not known says so")
    func sentences() {
        let day = Date(timeIntervalSince1970: 1_796_299_200)
        #expect(Ja.Settings.RecoveryKey.sentence(for: OrgRecoveryKey(org: "a", orgLabel: "Acme", state: .made)) == "Acme のリカバリーキーがあります。")
        #expect(Ja.Settings.RecoveryKey.sentence(for: OrgRecoveryKey(org: "a", orgLabel: "Acme", state: .made, madeAt: day)).hasPrefix("Acme のリカバリーキーがあります。20"))
        #expect(Ja.Settings.RecoveryKey.sentence(for: OrgRecoveryKey(org: "a", orgLabel: "Acme", state: .notMade)) == "Acme のリカバリーキーはまだありません。")
        #expect(Ja.Settings.RecoveryKey.sentence(for: OrgRecoveryKey(org: "a", orgLabel: "Acme", state: .notKnown)) == "このノードは、Acme のリカバリーキーがあるかどうかを答えませんでした。")
    }

    // MARK: The row

    @Test("the row is in the security group after the confirmation, only when it is offered, and says nothing before the node has answered")
    func row() {
        #expect(SettingsGroups.offering(isSpeedOffered: false, isRecoveryKeyOffered: true).first?.rows == [.devices, .confirm, .recoveryKey])
        #expect(SettingsGroups.offering(isSpeedOffered: false).first?.rows == [.devices, .confirm])
        let values = SettingsValues(deviceCount: nil, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "h", recoveryKey: .state(.notMade))
        #expect(values.text(of: .recoveryKey) == "まだありません")
        #expect(SettingsValues(deviceCount: nil, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "h").text(of: .recoveryKey) == nil, "no answer is not no key")
        #expect(SettingsRecoveryKey.state(.made).text == "あります" && SettingsRecoveryKey.state(.notKnown).text == "分かりません")
    }

    // MARK: The store

    @Test("the row is offered once the node has said it holds the root key of an org, and not before, and not for a viewer who holds none")
    func offered() async throws {
        let source = ScriptedMe()
        let store = OrgRecoveryKeysStore(source: source)
        #expect(!store.isOffered && SettingsRecoveryKey(store) == .unsaid)
        source.set(.success(try me([org("member", isRoot: false)])))
        await store.refresh()
        #expect(!store.isOffered, "an answer with no org the viewer holds the root of is no row")
        source.set(.success(try me([org("acme", key: #"{"isSet":false}"#), org("beta", key: #"{"isSet":true}"#)])))
        await store.refresh()
        #expect(store.isOffered && SettingsRecoveryKey(store) == .state(.notMade))
    }

    @Test("until the node has answered the row keeps its place, so that the rows below do not move; a failed first read lets it go, and an answer with no org holds none")
    func keepsItsPlace() async throws {
        let source = ScriptedMe()
        let store = OrgRecoveryKeysStore(source: source)
        #expect(store.isPending && SettingsGroups.offering(speed: nil, people: nil, history: nil, plugins: nil, recoveryKeys: store).first?.rows == [.devices, .confirm, .recoveryKey])
        await store.refresh()
        #expect(!store.isPending && SettingsGroups.offering(speed: nil, people: nil, history: nil, plugins: nil, recoveryKeys: store).first?.rows == [.devices, .confirm], "a read that failed is not waited for")
        source.set(.success(try me([org("member", isRoot: false)])))
        await store.refresh()
        #expect(!store.isPending && !store.isOffered, "the node answered: this viewer holds no root key")
        source.set(.success(try me([org("acme", key: #"{"isSet":true}"#)])))
        await store.refresh()
        #expect(!store.isPending && store.isOffered)
    }

    @Test("a read that fails leaves what was shown, and shows nothing when there was nothing")
    func failure() async throws {
        let source = ScriptedMe()
        let store = OrgRecoveryKeysStore(source: source)
        await store.refresh()
        #expect(store.keys == nil && !store.isOffered, "nothing to show is no row, and not an empty list")
        source.set(.success(try me([org("acme", key: #"{"isSet":true}"#)])))
        await store.refresh()
        source.set(.failure(NodeError.http(status: 503, message: nil)))
        await store.refresh()
        #expect(store.keys?.map(\.state) == [.made] && store.isOffered)
    }
}
