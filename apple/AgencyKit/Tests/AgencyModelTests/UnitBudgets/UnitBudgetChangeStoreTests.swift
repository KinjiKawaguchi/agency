@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakeSource: UnitBudgetChangeSource, @unchecked Sendable {
    private let lock = NSLock()
    private var capabilities = ["unitBudgetChanges"]
    private var me: Result<Me, any Error> = .failure(NodeError.http(status: 500, message: nil))
    private var answer: Result<UnitBudgetChangeAnswer, any Error> = .failure(NodeError.http(status: 500, message: nil))
    private(set) var sent: [String] = []
    private(set) var meReads = 0
    private var gates: [CheckedContinuation<Void, Never>] = []
    private var isGated = false

    func set(capabilities: [String]) { lock.withLock { self.capabilities = capabilities } }
    func set(me: Result<Me, any Error>) { lock.withLock { self.me = me } }
    func set(answer: Result<UnitBudgetChangeAnswer, any Error>) { lock.withLock { self.answer = answer } }
    func holdAnswers() { lock.withLock { isGated = true } }
    func releaseAnswers() {
        let waiting = lock.withLock { () -> [CheckedContinuation<Void, Never>] in isGated = false; defer { gates = [] }; return gates }
        waiting.forEach { $0.resume() }
    }

    func about() async throws -> About { About(capabilities: lock.withLock { capabilities }) }
    func me() async throws -> Me {
        try lock.withLock {
            meReads += 1
            return try me.get()
        }
    }

    func setUnitBudget(org: String, unit: String, weeklyBudgetUsd: Int) async throws -> UnitBudgetChangeAnswer {
        try await answered("set \(org)/\(unit) \(weeklyBudgetUsd)")
    }

    func clearUnitBudget(org: String, unit: String) async throws -> UnitBudgetChangeAnswer {
        try await answered("clear \(org)/\(unit)")
    }

    private func answered(_ call: String) async throws -> UnitBudgetChangeAnswer {
        // Only the first answer after `holdAnswers()` waits, so that a second change that is wrongly sent is answered and seen, not waited on for ever.
        let waits = lock.withLock { () -> Bool in sent.append(call); defer { isGated = false }; return isGated }
        if waits { await withCheckedContinuation { continuation in lock.withLock { gates.append(continuation) } } }
        return try lock.withLock { try answer.get() }
    }
}

@MainActor
@Suite("A unit's budget set or taken away from the app")
struct UnitBudgetChangeStoreTests {
    private static func me(isRoot: Bool = true, guest: Bool = false, held: [String] = []) throws -> Me {
        let guestPart = guest ? #","guest":{"member":"carol","org":"acme"}"# : ""
        let json = #"{"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":\#(isRoot),"teams":[]}],"rootChanges":[\#(held.joined(separator: ","))]\#(guestPart)}"#
        return try JSONDecoder().decode(Me.self, from: Data(json.utf8))
    }

    private static func change(_ id: String, _ kind: String, unit: String = "dev", budget: Int? = nil, org: String = "acme") -> String {
        let amount = budget.map { #","weeklyBudgetUsd":\#($0)"# } ?? ""
        return #"{"id":"\#(id)","org":"\#(org)","what":"x","receivedAt":"2026-12-06T10:00:00Z","kind":"\#(kind)","unit":"\#(unit)"\#(amount)}"#
    }

    private static let held = UnitBudgetChangeAnswer.held(pending: "h1", exceeded: [])
    private static let changed = UnitBudgetChangeAnswer.changed(org: "acme", unit: "dev", version: 7, exceeded: ["top"])

    private func owner() async throws -> (UnitBudgetChangeStore, FakeSource) {
        let source = FakeSource()
        source.set(me: .success(try Self.me()))
        let store = UnitBudgetChangeStore(source: source)
        await store.refresh(org: "acme")
        return (store, source)
    }

    @Test("the controls are offered to the owner of the org's root key on a node that takes the change, and to no one before it has answered")
    func access() async throws {
        let source = FakeSource()
        source.set(me: .success(try Self.me()))
        let store = UnitBudgetChangeStore(source: source)
        #expect(!store.canChange(org: "acme"))
        await store.refresh(org: "acme")
        #expect(store.canChange(org: "acme"))
        #expect(!store.canChange(org: "other"))
    }

    @Test("a member who is not the root's owner, a guest of the node, and a node without the capability get none", arguments: ["member", "guest", "node"])
    func notOffered(who: String) async throws {
        let source = FakeSource()
        switch who {
        case "member": source.set(me: .success(try Self.me(isRoot: false)))
        case "guest": source.set(me: .success(try Self.me(guest: true)))
        default:
            source.set(me: .success(try Self.me()))
            source.set(capabilities: ["unitBudgets"])
        }
        let store = UnitBudgetChangeStore(source: source)
        await store.refresh(org: "acme")
        #expect(!store.canChange(org: "acme"))
    }

    @Test("a refusal ends the controls and the org is not asked again; any other failure keeps what was known", arguments: [403, 404])
    func refused(status: Int) async throws {
        let (store, source) = try await owner()
        source.set(me: .failure(NodeError.http(status: 500, message: nil)))
        await store.refresh(org: "acme")
        #expect(store.canChange(org: "acme"))
        source.set(me: .failure(NodeError.http(status: status, message: nil)))
        await store.refresh(org: "acme")
        #expect(!store.canChange(org: "acme"))
        let reads = source.meReads
        source.set(me: .success(try Self.me()))
        await store.refresh(org: "acme")
        #expect(source.meReads == reads && !store.canChange(org: "acme"))
    }

    @Test("the changes the node holds for the unit are the notices; another unit's and another kind are not")
    func notices() async throws {
        let source = FakeSource()
        source.set(me: .success(try Self.me(held: [
            Self.change("a", "setUnitBudget", budget: 800), Self.change("b", "clearUnitBudget"), Self.change("c", "setUnitBudget"),
            Self.change("d", "setUnitBudget", unit: "ops", budget: 5), Self.change("e", "addMember"), Self.change("f", "setUnitBudget", budget: 9, org: "other"),
        ])))
        let store = UnitBudgetChangeStore(source: source)
        await store.refresh(org: "acme")
        let notices = store.notices(org: "acme", unit: "dev")
        #expect(notices.map(\.id) == ["a", "b", "c"])
        #expect(notices.map(\.notice) == [.setting(800), .removing, .unspecified])
        #expect(store.isWaiting(org: "acme", unit: "dev") && !store.isWaiting(org: "acme", unit: "qa"))
    }

    @Test("a notice says the change and what stays until it is signed")
    func sentences() {
        #expect(UnitBudgetNotice.setting(800).sentence(budget: 500) == Ja.UnitBudgetEditor.setting("$800") + Ja.UnitBudgetEditor.stays("$500"))
        #expect(UnitBudgetNotice.removing.sentence(budget: nil) == Ja.UnitBudgetEditor.removing + Ja.UnitBudgetEditor.staysUnset)
        #expect(UnitBudgetNotice.unspecified.sentence(budget: 0) == Ja.UnitBudgetEditor.waitingSignature + Ja.UnitBudgetEditor.stays("$0"))
    }

    @Test("a set is sent for the unit with the whole dollars, and a clear without an amount")
    func sends() async throws {
        let (store, source) = try await owner()
        source.set(answer: .success(Self.held))
        #expect(await store.send(org: "acme", unit: "dev", value: 800))
        #expect(await store.send(org: "acme", unit: "dev", value: nil))
        #expect(source.sent == ["set acme/dev 800", "clear acme/dev"])
    }

    @Test("a held change waits until the desk has been read again, and then the node's own list says it")
    func heldWaitsForARead() async throws {
        let (store, source) = try await owner()
        source.set(answer: .success(Self.held))
        _ = await store.send(org: "acme", unit: "dev", value: 800)
        #expect(store.isWaiting(org: "acme", unit: "dev"))
        #expect(store.receipt(org: "acme", unit: "dev")?.value == 800)
        #expect(store.pending(org: "acme", unit: "dev") == [.init(id: "received", notice: .setting(800))], "until the desk is read the change just sent is what waits")
        await store.refresh(org: "acme")
        #expect(!store.isWaiting(org: "acme", unit: "dev"), "the node no longer holds it: it was signed or dropped")
        #expect(store.pending(org: "acme", unit: "dev").isEmpty)
        source.set(me: .success(try Self.me(held: [Self.change("a", "setUnitBudget", budget: 800)])))
        await store.refresh(org: "acme")
        #expect(store.isWaiting(org: "acme", unit: "dev"))
    }

    @Test("a signed change waits for nothing")
    func signed() async throws {
        let (store, source) = try await owner()
        source.set(answer: .success(Self.changed))
        #expect(await store.send(org: "acme", unit: "dev", value: 800))
        #expect(!store.isWaiting(org: "acme", unit: "dev"))
        #expect(store.receipt(org: "acme", unit: "dev")?.answer == Self.changed)
    }

    @Test("a change of one unit does not make another wait")
    func perUnit() async throws {
        let (store, source) = try await owner()
        source.set(answer: .success(Self.held))
        _ = await store.send(org: "acme", unit: "dev", value: 800)
        #expect(!store.isWaiting(org: "acme", unit: "ops") && store.receipt(org: "acme", unit: "ops") == nil)
    }

    @Test("a change is never sent twice at once")
    func once() async throws {
        let (store, source) = try await owner()
        source.set(answer: .success(Self.held))
        source.holdAnswers()
        let first = Task { await store.send(org: "acme", unit: "dev", value: 800) }
        while !store.isSending(org: "acme", unit: "dev") { await Task.yield() }
        #expect(await store.send(org: "acme", unit: "dev", value: 900) == false)
        source.releaseAnswers()
        #expect(await first.value)
        #expect(source.sent == ["set acme/dev 800"] && !store.isSending(org: "acme", unit: "dev"))
    }

    @Test("a refusal of the content says the node's reason and leaves the controls")
    func contentRefused() async throws {
        let (store, source) = try await owner()
        source.set(answer: .failure(NodeError.http(status: 409, message: "unit dev has a plan")))
        #expect(await store.send(org: "acme", unit: "dev", value: 800) == false)
        #expect(store.failure(org: "acme", unit: "dev") == WriteFailure.tail(status: 409, reason: "unit dev has a plan"))
        #expect(store.canChange(org: "acme") && store.receipt(org: "acme", unit: "dev") == nil)
        source.set(answer: .success(Self.held))
        _ = await store.send(org: "acme", unit: "dev", value: 800)
        #expect(store.failure(org: "acme", unit: "dev") == nil, "a new try clears what the last one said")
    }

    @Test("a node that is busy says it can be asked again, in the web's words")
    func busy() async throws {
        let (store, source) = try await owner()
        source.set(answer: .failure(NodeError.http(status: 503, message: nil)))
        _ = await store.send(org: "acme", unit: "dev", value: 800)
        #expect(store.failure(org: "acme", unit: "dev") == Ja.UnitBudgetEditor.busy)
        source.set(answer: .failure(NodeError.busy(status: 503, message: nil, retryAfter: 3)))
        _ = await store.send(org: "acme", unit: "dev", value: 800)
        #expect(store.failure(org: "acme", unit: "dev") == Ja.UnitBudgetEditor.busy)
    }

    @Test("a refusal of the owner's right ends the controls", arguments: [403, 404])
    func rightRefused(status: Int) async throws {
        let (store, source) = try await owner()
        source.set(answer: .failure(NodeError.http(status: status, message: nil)))
        _ = await store.send(org: "acme", unit: "dev", value: 800)
        #expect(!store.canChange(org: "acme"))
        #expect(store.failure(org: "acme", unit: "dev") == WriteFailure.tail(status: status, reason: nil))
    }
}
