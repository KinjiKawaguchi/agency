@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

private enum Keys {
    static let own = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))
    static let phone = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0c, count: 32))
    static let laptop = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0d, count: 32))
    static func id(_ signer: SoftwareP256Signer) -> String { signer.publicKey.fingerprint.deviceID }
}

private func device(_ signer: SoftwareP256Signer, _ label: String) -> String {
    #"{"addedAt":"2026-11-24T12:00:00Z","id":"\#(Keys.id(signer))","label":"\#(label)","publicKey":"\#(signer.publicKey.string)"}"#
}

private func list(_ orgs: [(String, [String])]) -> DeviceList {
    let body = orgs.map { #"{"org":"\#($0.0)","devices":[\#($0.1.joined(separator: ","))]}"# }.joined(separator: ",")
    return try! JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[\#(body)],"requests":[]}"#.utf8))
}

private func plan(_ devices: DeviceList, typed: String = "", of signer: SoftwareP256Signer = Keys.phone) -> DeviceRenamePlan {
    DeviceRenamePlan(for: signer.publicKey.string, in: devices, ownKey: Keys.own.publicKey.string, typed: typed)
}

@Suite("Device rename plan")
struct DeviceRenamePlanTests {
    private let both = [device(Keys.own, "This phone"), device(Keys.phone, "Old phone")]

    @Test("the device is renamed in each org that lists it where this device is added, signed as this device's own id there, over the id the node gave")
    func targets() {
        let renaming = plan(list([("acme", both), ("beta", both)]), typed: "  Work phone ")
        #expect(renaming.label == "Work phone" && renaming.problem == nil && renaming.canSave && renaming.canSign)
        #expect(renaming.targets == [.init(org: "acme", deviceID: Keys.id(Keys.phone), signer: Keys.id(Keys.own)), .init(org: "beta", deviceID: Keys.id(Keys.phone), signer: Keys.id(Keys.own))])
        #expect(renaming.stillIn.isEmpty && renaming.listedIn == ["acme", "beta"] && !renaming.isGone)
    }

    @Test("an org that already gives the name is not asked, and nothing is to be saved when every org does")
    func alreadyGiven() {
        let devices = list([("acme", [device(Keys.own, "This phone"), device(Keys.phone, "Work phone")]), ("beta", both)])
        #expect(plan(devices, typed: "Work phone").targets.map(\.org) == ["beta"])
        let same = plan(list([("acme", [device(Keys.own, "This phone"), device(Keys.phone, "Work phone")])]), typed: "Work phone")
        #expect(same.targets.isEmpty && !same.canSave && same.problem == nil)
    }

    @Test("an org where this device is not added keeps the old name and is named; with no org to sign in, there is no way to rename")
    func notAddedHere() {
        let devices = list([("acme", both), ("beta", [device(Keys.phone, "Old phone"), device(Keys.laptop, "Laptop")])])
        let partly = plan(devices, typed: "Work phone")
        #expect(partly.targets.map(\.org) == ["acme"] && partly.stillIn == ["beta"] && partly.canSign)
        let nowhere = plan(list([("beta", [device(Keys.phone, "Old phone"), device(Keys.laptop, "Laptop")])]), typed: "Work phone")
        #expect(nowhere.targets.isEmpty && nowhere.stillIn == ["beta"] && !nowhere.canSign && !nowhere.canSave)
    }

    @Test("a name that is empty, or has more than 80 characters as the node counts them, cannot be saved; 80 can")
    func problems() {
        let devices = list([("acme", both)])
        #expect(plan(devices, typed: "").problem == .empty && plan(devices, typed: " \n ").problem == .empty)
        #expect(plan(devices, typed: String(repeating: "端", count: 80)).canSave)
        #expect(plan(devices, typed: String(repeating: "端", count: 81)).problem == .long)
        // 41 letters each written as a base letter and a combining accent: 41 characters on screen, 82 as the node counts them.
        let accented = String(repeating: "e\u{301}", count: 41)
        #expect(accented.count == 41 && plan(devices, typed: accented).problem == .long && !plan(devices, typed: accented).canSave)
    }

    @Test("orgs that give the device different names are listed by name, and agree when they give one")
    func apart() {
        let split = plan(list([("acme", [device(Keys.own, "x"), device(Keys.phone, "Old phone")]), ("beta", [device(Keys.own, "x"), device(Keys.phone, "Phone")]), ("lab", [device(Keys.own, "x"), device(Keys.phone, "Old phone")])]))
        #expect(split.apart == [.init(label: "Old phone", orgs: ["acme", "lab"]), .init(label: "Phone", orgs: ["beta"])])
        #expect(plan(list([("acme", both), ("beta", both)])).apart.isEmpty)
    }

    @Test("a device no org lists any more is gone")
    func gone() {
        let removed = plan(list([("acme", [device(Keys.own, "This phone")])]), typed: "Work phone")
        #expect(removed.isGone && removed.targets.isEmpty && !removed.canSave)
    }
}

private final class RenamePoster: DeviceChangePoster, @unchecked Sendable {
    private let lock = NSLock()
    let devices: DeviceList
    var queue: [Result<DeviceChangeResult, Error>] = []
    private var _submitted: [SignedDeviceChange] = []
    private var times = 0
    init(_ devices: DeviceList) { self.devices = devices }
    func about() async throws -> About { About(capabilities: ["deviceRename"]) }
    func submitFirstDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult { throw NodeError.notSignedIn }
    var submitted: [SignedDeviceChange] { lock.withLock { _submitted } }
    func me() async throws -> Me { Fixture.decode(Me.self, "me") }
    func devices() async throws -> DeviceList { devices }
    func refreshSession() async throws -> Session { try JSONDecoder().decode(Session.self, from: Data(#"{"writeToken":"w","now":"2026-11-24T12:00:00Z"}"#.utf8)) }
    func nodeNow() async -> Date { lock.withLock { times += 1; return Date(timeIntervalSince1970: 1_795_521_600 + Double(times)) } }
    func submitDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult {
        let next = lock.withLock { () -> Result<DeviceChangeResult, Error> in
            _submitted.append(change)
            return queue.isEmpty ? .success(DeviceChangeResult(outcome: .applied, message: nil)) : queue.removeFirst()
        }
        return try next.get()
    }
}

private final class ReasonSigner: DeviceSigner, @unchecked Sendable {
    var custody: DeviceKeyCustody { .claiming(.hardware, of: publicKey) }
    private let lock = NSLock()
    private var _reasons: [String] = []
    var publicKey: DevicePublicKey { Keys.own.publicKey }
    var reasons: [String] { lock.withLock { _reasons } }
    func sign(_ text: Data, reason: String) async throws -> Data {
        lock.withLock { _reasons.append(reason) }
        return try await Keys.own.sign(text, reason: reason)
    }
    /// Asks once for all of them, as the app's signer does.
    func signEach(_ texts: [Data], reason: String) async throws -> [Data] {
        lock.withLock { _reasons.append(reason) }
        var signatures: [Data] = []
        for text in texts { signatures.append(try await Keys.own.sign(text, reason: reason)) }
        return signatures
    }
}

@Suite("Device rename sender")
struct DeviceRenameSenderTests {
    private let both = [device(Keys.own, "This phone"), device(Keys.phone, "Old phone")]

    @Test("a rename is a change for each org, signed by this device as its own id there, over the device's id as the node gave it, after one Face ID naming it and how many orgs it signs")
    func signs() async throws {
        let devices = list([("acme", both), ("beta", both)])
        let poster = RenamePoster(devices)
        let signer = ReasonSigner()
        let answers = try await DeviceChangeSender(poster: poster, signer: signer).rename(plan(devices, typed: "Work phone"))
        #expect(answers.count == 2 && poster.submitted.map(\.change.org) == ["acme", "beta"] && poster.submitted.allSatisfy { $0.signer == Keys.id(Keys.own) })
        for sent in poster.submitted {
            #expect(sent.change.operation == .rename(device: Keys.id(Keys.phone), label: "Work phone"))
            let text = try signedText(kind: .device, body: sent.change.json)
            #expect(Keys.own.publicKey.verifies(try #require(Data(base64Encoded: sent.signature)), over: text))
        }
        #expect(signer.reasons == ["ブラウザやアプリの名前を変える: Work phone（2 つの組織で、まとめて署名します）"])
    }

    @Test("the sheet names no count for a rename in one org")
    func oneOrgSaysNoCount() async throws {
        let devices = list([("acme", both)])
        let signer = ReasonSigner()
        _ = try await DeviceChangeSender(poster: RenamePoster(devices), signer: signer).rename(plan(devices, typed: "Work phone"))
        #expect(signer.reasons == ["ブラウザやアプリの名前を変える: Work phone"])
    }

    @Test("a name that cannot be sent signs nothing and sends nothing; neither does a plan with no org to send to")
    func refused() async throws {
        let devices = list([("acme", both)])
        let poster = RenamePoster(devices)
        let signer = ReasonSigner()
        let sender = DeviceChangeSender(poster: poster, signer: signer)
        for typed in ["", String(repeating: "a", count: 81)] {
            await #expect(throws: DeviceChangeSenderError.unusableName) { _ = try await sender.rename(plan(devices, typed: typed)) }
        }
        let nothing = try await sender.rename(plan(list([("acme", [device(Keys.own, "This phone"), device(Keys.phone, "Work phone")])]), typed: "Work phone"))
        #expect(nothing.isEmpty && poster.submitted.isEmpty && signer.reasons.isEmpty)
    }

    @Test("one org's refusal does not keep the others from being asked, and each answer is returned with its org")
    func eachOrgOnItsOwn() async throws {
        let devices = list([("acme", both), ("beta", both), ("lab", both)])
        let poster = RenamePoster(devices)
        poster.queue = [.failure(NodeError.http(status: 409, message: "no")), .success(DeviceChangeResult(outcome: .pending, message: nil))]
        let answers = try await DeviceChangeSender(poster: poster, signer: ReasonSigner()).rename(plan(devices, typed: "Work phone"))
        #expect(poster.submitted.map(\.change.org) == ["acme", "beta", "lab"], "every org is asked")
        guard case .failed(let first, _) = answers[0], case .answered(let second, let held) = answers[1], case .answered(let third, let done) = answers[2] else {
            Issue.record("the answers are not in the order sent: \(answers)")
            return
        }
        #expect((first, second, third) == ("acme", "beta", "lab") && held.outcome == .pending && done.outcome == .applied)
    }
}

@MainActor
@Suite("Device rename outcome")
struct DeviceRenameOutcomeTests {
    private let both = [device(Keys.own, "This phone"), device(Keys.phone, "Old phone")]

    private func outcome(_ plan: DeviceRenamePlan, _ answers: [DeviceRenameAnswer]) -> DeviceRenameOutcome {
        DeviceRenameOutcome(plan: plan, answers: answers) { WriteFailure.tail(of: $0) }
    }

    private func result(_ outcome: DeviceChangeResult.Outcome, _ message: String? = nil) -> DeviceChangeResult { DeviceChangeResult(outcome: outcome, message: message) }

    @Test("every org took it: the name is told, and nothing stays on the row")
    func renamedEverywhere() {
        let done = outcome(plan(list([("acme", both), ("beta", both)]), typed: "Work phone"), [.answered(org: "acme", result(.applied)), .answered(org: "beta", result(.delivered))])
        #expect(done.notice == "名前をWork phoneに変えました。" && done.notes.isEmpty && done.stillOld.isEmpty)
    }

    @Test("where the root's node holds it, it says so with the command; where it failed, why; and which orgs still give the old name")
    func partly() {
        let devices = list([("acme", both), ("beta", both), ("lab", both), ("far", [device(Keys.phone, "Old phone"), device(Keys.laptop, "Laptop")])])
        let told = outcome(plan(devices, typed: "Work phone"), [
            .answered(org: "acme", result(.applied)), .answered(org: "beta", result(.pending)), .failed(org: "lab", NodeError.http(status: 409, message: "no")),
        ])
        #expect(told.notice == "acmeで、名前をWork phoneに変えました。")
        #expect(told.notes == [
            "このアプリはfarに追加されていないため、そこでは新しい名前に署名できません。",
            "新しい名前を送りました。組織の鍵のノードが署名すると有効になります。そのノードで agency root-sign を実行してください。",
            "labでは名前を変えられませんでした: ノードが受け付けませんでした: 「no」",
            "beta、lab、farでは、まだ元の名前のままです。",
        ])
    }

    @Test("an org that cannot be signed in, or that holds the rename, keeps the old name even when the other orgs took it: the notice says only where it changed")
    func someOrgsOnly() {
        let withoutSigner = list([("acme", both), ("far", [device(Keys.phone, "Old phone"), device(Keys.laptop, "Laptop")])])
        let unsigned = outcome(plan(withoutSigner, typed: "Work phone"), [.answered(org: "acme", result(.applied))])
        #expect(unsigned.failed.isEmpty && unsigned.held.isEmpty && unsigned.notice == "acmeで、名前をWork phoneに変えました。")
        let held = outcome(plan(list([("acme", both), ("beta", both)]), typed: "Work phone"), [.answered(org: "acme", result(.applied)), .answered(org: "beta", result(.pending))])
        #expect(held.notice == "acmeで、名前をWork phoneに変えました。")
    }

    @Test("when no org took it nothing is said to have changed; a node asleep and an answer this app does not know are said as they are")
    func nothingChanged() {
        let devices = list([("acme", both), ("beta", both)])
        let held = outcome(plan(devices, typed: "Work phone"), [.answered(org: "acme", result(.pending)), .answered(org: "beta", result(.unknown("later"), "It will take a while."))])
        #expect(held.notice == nil && held.stillOld == ["acme", "beta"] && held.notes.contains("betaでは名前を変えられませんでした: It will take a while."))
        let asleep = outcome(plan(list([("acme", both)]), typed: "Work phone"), [.answered(org: "acme", result(.queued, "node asleep"))])
        #expect(asleep.notice == "名前をWork phoneに変えました。" && asleep.notes == [Ja.Devices.queued("node asleep")])
    }
}

private final class RenameSource: DevicesSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _list: DeviceList
    private let capabilities: [String]
    init(_ list: DeviceList, capabilities: [String] = ["deviceRename"]) { (_list, self.capabilities) = (list, capabilities) }
    func set(_ list: DeviceList) { lock.withLock { _list = list } }
    func devices() async throws -> DeviceList { lock.withLock { _list } }
    func heldChanges() async throws -> [RootChangeRef] { [] }
    func about() async throws -> About { About(capabilities: capabilities) }
}

private struct NoApproval: DeviceApprover {
    func approve(_ request: DeviceRequest, shown: DeviceFacts.AddPlan) async throws -> [DeviceChangeResult] { throw NodeError.notSignedIn }
}

private final class ScriptedRenamer: DeviceRenamer, @unchecked Sendable {
    private let lock = NSLock()
    private var _plans: [DeviceRenamePlan] = []
    var answers: Result<[DeviceRenameAnswer], Error> = .success([])
    var plans: [DeviceRenamePlan] { lock.withLock { _plans } }
    func rename(_ plan: DeviceRenamePlan) async throws -> [DeviceRenameAnswer] {
        lock.withLock { _plans.append(plan) }
        return try answers.get()
    }
}

@MainActor
@Suite("Device rename store")
struct DeviceRenameStoreTests {
    private let both = [device(Keys.own, "This phone"), device(Keys.phone, "Old phone")]

    private func store(_ source: RenameSource, _ renamer: (any DeviceRenamer)?) -> DevicesStore {
        DevicesStore(source: source, adder: NoApproval(), ownKey: Keys.own.publicKey, renamer: renamer)
    }

    private func row(_ store: DevicesStore) throws -> DeviceFacts.Row {
        try #require(store.rows.first { $0.publicKey == Keys.phone.publicKey.string })
    }

    @Test("a rename is offered only where this build can make one, the node lists deviceRename, and its list has been read")
    func offered() async {
        let source = RenameSource(list([("acme", both)]))
        let without = store(source, nil)
        await without.refresh()
        #expect(!without.offersRename)
        let with = store(source, ScriptedRenamer())
        #expect(!with.offersRename, "not before the list is read")
        await with.refresh()
        #expect(with.offersRename)
        let oldNode = store(RenameSource(list([("acme", both)]), capabilities: []), ScriptedRenamer())
        await oldNode.refresh()
        #expect(!oldNode.offersRename, "a node that does not list deviceRename does not take the op")
    }

    @Test("a name that cannot be saved asks nothing of the node")
    func unusable() async throws {
        let renamer = ScriptedRenamer()
        let store = store(RenameSource(list([("acme", both)])), renamer)
        await store.refresh()
        for typed in ["", " ", String(repeating: "a", count: 81), "Old phone"] { await store.rename(try row(store), to: typed) }
        #expect(renamer.plans.isEmpty && store.renamedNotice == nil && store.renameFailures.isEmpty)
    }

    @Test("the list is read again and the plan is made from it: an org that took the name meanwhile is not asked, and what the node answered is said")
    func freshPlan() async throws {
        let source = RenameSource(list([("acme", both), ("beta", both)]))
        let renamer = ScriptedRenamer()
        renamer.answers = .success([.answered(org: "beta", DeviceChangeResult(outcome: .applied, message: nil))])
        let store = store(source, renamer)
        await store.refresh()
        let target = try row(store)
        source.set(list([("acme", [device(Keys.own, "This phone"), device(Keys.phone, "Work phone")]), ("beta", both)]))
        await store.rename(target, to: "Work phone")
        #expect(renamer.plans.map(\.targets.count) == [1] && renamer.plans.first?.targets.first?.org == "beta")
        #expect(store.renamedNotice == "名前をWork phoneに変えました。" && store.renameNotes[target.id] == [] && store.renaming.isEmpty)
        store.dismissRenamedNotice()
        #expect(store.renamedNotice == nil)
    }

    @Test("a device removed meanwhile is told as gone and nothing is signed")
    func goneMeanwhile() async throws {
        let source = RenameSource(list([("acme", both)]))
        let renamer = ScriptedRenamer()
        let store = store(source, renamer)
        await store.refresh()
        let target = try row(store)
        source.set(list([("acme", [device(Keys.own, "This phone")])]))
        await store.rename(target, to: "Work phone")
        #expect(renamer.plans.isEmpty && store.renameFailures[target.id] == Ja.Devices.Rename.gone)
    }

    @Test("a rename the root's node holds says where, with the command, and the row says which orgs still give the old name; a failure says why")
    func heldAndFailed() async throws {
        let source = RenameSource(list([("acme", both), ("beta", both)]))
        let renamer = ScriptedRenamer()
        renamer.answers = .success([.answered(org: "acme", DeviceChangeResult(outcome: .pending, message: nil)), .failed(org: "beta", NodeError.http(status: 409, message: "no"))])
        let store = store(source, renamer)
        await store.refresh()
        let target = try row(store)
        await store.rename(target, to: "Work phone")
        #expect(store.renamedNotice == nil)
        #expect(store.renameLines(for: target) == [
            "新しい名前を送りました。組織の鍵のノードが署名すると有効になります。そのノードで agency root-sign を実行してください。",
            "betaでは名前を変えられませんでした: ノードが受け付けませんでした: 「no」",
            "acme、betaでは、まだ元の名前のままです。",
        ])
        renamer.answers = .failure(NodeError.http(status: 403, message: "refused"))
        await store.rename(target, to: "Another")
        #expect(store.renameFailures[target.id] == "名前を変えられませんでした: このノードでは、この操作は許されていません。")
    }

    @Test("a rename under way is not started again while it is")
    func inFlight() async throws {
        let renamer = HoldingRenamer()
        let store = store(RenameSource(list([("acme", both)])), renamer)
        await store.refresh()
        let target = try row(store)
        let first = Task { await store.rename(target, to: "Work phone") }
        await waitUntil { renamer.isHolding }
        #expect(store.renaming == [target.id])
        await store.rename(target, to: "Another")
        #expect(renamer.count == 1)
        renamer.release()
        await first.value
        #expect(store.renaming.isEmpty)
    }

    @Test("a device this app is not added beside is told so on its row, and offers no rename")
    func cannotSign() async throws {
        let store = store(RenameSource(list([("acme", both), ("beta", [device(Keys.phone, "Old phone"), device(Keys.laptop, "Laptop")])])), ScriptedRenamer())
        await store.refresh()
        let laptop = try #require(store.rows.first { $0.publicKey == Keys.laptop.publicKey.string })
        #expect(store.renamePlan(for: laptop)?.canSign == false)
        #expect(store.renameLines(for: laptop) == ["このアプリはbetaに追加されていないため、そこでは新しい名前に署名できません。"])
    }
}

private final class HoldingRenamer: DeviceRenamer, @unchecked Sendable {
    private let lock = NSLock()
    private var gate: CheckedContinuation<Void, Never>?
    private var calls = 0
    var isHolding: Bool { lock.withLock { gate != nil } }
    var count: Int { lock.withLock { calls } }
    func release() { lock.withLock { let waiting = gate; gate = nil; return waiting }?.resume() }
    func rename(_ plan: DeviceRenamePlan) async throws -> [DeviceRenameAnswer] {
        lock.withLock { calls += 1 }
        await withCheckedContinuation { continuation in lock.withLock { gate = continuation } }
        return []
    }
}
