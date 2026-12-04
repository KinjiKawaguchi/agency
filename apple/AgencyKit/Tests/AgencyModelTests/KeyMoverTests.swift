@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

private struct Failure: Error, CustomStringConvertible {
    let description: String
}

/// What was done, in order, by the stand-in vault and node.
private final class Journal: @unchecked Sendable {
    private let lock = NSLock()
    private var _steps: [String] = []
    var steps: [String] { lock.withLock { _steps } }
    func add(_ step: String) { lock.withLock { _steps.append(step) } }
}

private final class FakeVault: KeyMoveVault, @unchecked Sendable {
    let journal: Journal
    let signer: any DeviceSigner
    var stageFails = false
    var promoteFails = false
    var deleteFails = false

    init(journal: Journal, signer: any DeviceSigner) {
        self.journal = journal
        self.signer = signer
    }

    func stageNewKey(host: String) throws -> any DeviceSigner {
        journal.add("stage")
        if stageFails { throw Failure(description: "no Secure Enclave") }
        return signer
    }

    func promoteStagedKey(host: String) throws {
        journal.add("promote")
        if promoteFails { throw Failure(description: "the Keychain refused") }
    }

    func deleteEarlierKey(host: String) throws {
        journal.add("deleteEarlier")
        if deleteFails { throw Failure(description: "the Keychain refused") }
    }
}

/// The node, the earlier key's adder and its remover, with one list that each of them changes as the node would.
private final class FakeNode: PairingClient, DeviceAdder, DeviceRemover, @unchecked Sendable {
    let journal: Journal
    let earlier: String
    let new: String
    private let lock = NSLock()
    private var orgs: [String: [(id: String, key: String)]]
    private var requested: Bool
    /// Whether the node takes an addition at once; when not, it holds it, as for the root's presence.
    var takesAdditions = true
    /// When set, the node takes the addition in this org only.
    var addsOnlyIn: String?
    var addFails = false
    var removeFails = false
    var requestFails = false

    init(journal: Journal, earlier: String, new: String, orgs: [String], newAlreadyListed: Bool = false, newAlreadyAsked: Bool = false) {
        self.journal = journal
        self.earlier = earlier
        self.new = new
        self.orgs = Dictionary(uniqueKeysWithValues: orgs.map { org in
            (org, [("d-earlier", earlier), ("d-other", "other-key")] + (newAlreadyListed ? [("d-new", new)] : []))
        })
        requested = newAlreadyAsked
    }

    func listedKeys(in org: String) -> [String] { lock.withLock { orgs[org]?.map(\.key) ?? [] } }

    func devices() async throws -> DeviceList {
        lock.withLock {
            let parts = orgs.sorted { $0.key < $1.key }.map { org, devices in
                let items = devices.map { #"{"addedAt":"2026-11-24T12:00:00Z","id":"\#($0.id)","label":"iPhone","publicKey":"\#($0.key)"}"# }
                return #"{"org":"\#(org)","devices":[\#(items.joined(separator: ","))]}"#
            }
            let request = requested ? [#"{"deviceId":"d-new","label":"iPhone","pairingCode":"a652-124a-fda7","publicKey":"\#(new)","requestedAt":"2026-11-24T12:00:00Z"}"#] : []
            let json = #"{"orgs":[\#(parts.joined(separator: ","))],"requests":[\#(request.joined(separator: ","))]}"#
            return try! JSONDecoder().decode(DeviceList.self, from: Data(json.utf8))
        }
    }

    func about() async throws -> About { About(capabilities: []) }

    func requestDevice(label: String, publicKey: String, custody: Custody?) async throws -> DeviceRequest {
        journal.add("request")
        if requestFails { throw Failure(description: "the node refused the request") }
        lock.withLock { requested = true }
        return Fixture.decode(DeviceRequest.self, "device-request")
    }

    func add(_ request: DeviceRequest) async throws -> [DeviceChangeResult] {
        journal.add("add")
        if addFails { throw Failure(description: "Face ID is locked out") }
        if takesAdditions {
            lock.withLock { for org in orgs.keys where addsOnlyIn == nil || org == addsOnlyIn { orgs[org]?.append(("d-new", new)) } }
        }
        return []
    }

    func remove(_ plan: DeviceRemovalPlan) async throws -> [DeviceChangeResult] {
        journal.add("remove")
        if removeFails { throw Failure(description: "the sign-in ended") }
        lock.withLock { for target in plan.targets { orgs[target.org]?.removeAll { $0.id == target.deviceID } } }
        return []
    }
}

@MainActor
@Suite("KeyMover")
struct KeyMoverTests {
    private let earlierSigner = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))
    private let newSigner = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0c, count: 32))

    private struct Rig {
        let mover: KeyMover
        let journal: Journal
        let vault: FakeVault
        let node: FakeNode
    }

    private func rig(
        orgs: [String] = ["acme"], newAlreadyListed: Bool = false, newAlreadyAsked: Bool = false, kept: KeptDecisions = .noneKept,
        configure: (FakeVault, FakeNode) -> Void = { _, _ in }
    ) -> Rig {
        let journal = Journal()
        let vault = FakeVault(journal: journal, signer: newSigner)
        let node = FakeNode(
            journal: journal, earlier: earlierSigner.publicKey.string, new: newSigner.publicKey.string, orgs: orgs,
            newAlreadyListed: newAlreadyListed, newAlreadyAsked: newAlreadyAsked
        )
        configure(vault, node)
        let mover = KeyMover(
            host: "node.example", vault: vault, node: node, adder: node, remover: node, label: "iPhone", earlier: earlierSigner.publicKey, keptDecisions: { kept }
        )
        return Rig(mover: mover, journal: journal, vault: vault, node: node)
    }

    @Test("the move goes in one order: stage the new key, it asks, the earlier key adds it, the new key becomes the one in use, the earlier key removes itself, its handle goes last")
    func order() async throws {
        let rig = rig(orgs: ["acme", "beta"])
        let outcome = try await rig.mover.move()
        #expect(outcome == .moved)
        #expect(rig.journal.steps == ["stage", "request", "add", "promote", "remove", "deleteEarlier"])
        for org in ["acme", "beta"] {
            let keys = rig.node.listedKeys(in: org)
            #expect(keys.contains(newSigner.publicKey.string) && !keys.contains(earlierSigner.publicKey.string), Comment(rawValue: org))
        }
    }

    @Test("the earlier key stays in use until the node has taken the addition: held for the root's presence, nothing is promoted, removed or deleted")
    func additionNotTakenKeepsTheEarlierKey() async throws {
        let rig = rig { _, node in node.takesAdditions = false }
        let outcome = try await rig.mover.move()
        #expect(outcome == .additionNotTaken)
        #expect(rig.journal.steps == ["stage", "request", "add"])
        #expect(rig.node.listedKeys(in: "acme").contains(earlierSigner.publicKey.string))
    }

    @Test("an addition that the node took in one org and not in another is not taken: the earlier key lists in both, and is still the one in use")
    func partlyTakenIsNotTaken() async throws {
        let rig = rig(orgs: ["acme", "beta"]) { _, node in node.addsOnlyIn = "acme" }
        let outcome = try await rig.mover.move()
        #expect(outcome == .additionNotTaken)
        #expect(rig.journal.steps == ["stage", "request", "add"])
    }

    @Test("the earlier handle is deleted only after its removal is signed and sent: a removal that fails leaves the handle, the new key in use, and says so")
    func handleGoesOnlyAfterTheRemoval() async throws {
        let rig = rig { _, node in node.removeFails = true }
        let outcome = try await rig.mover.move()
        guard case .movedEarlierKept = outcome else { Issue.record("should say the earlier key is kept: \(outcome)"); return }
        #expect(rig.journal.steps == ["stage", "request", "add", "promote", "remove"])
        #expect(!rig.journal.steps.contains("deleteEarlier"))
    }

    @Test("a handle that cannot be deleted is said, and the move is still the new key in use")
    func deleteFailure() async throws {
        let rig = rig { vault, _ in vault.deleteFails = true }
        let outcome = try await rig.mover.move()
        #expect(outcome == .movedEarlierKept("the Keychain refused"))
    }

    @Test("decisions signed with the earlier key that are kept on this phone stop the move before anything is made")
    func keptDecisionsStopIt() async {
        for kept in [KeptDecisions.kept, .unreadable] {
            let rig = rig(kept: kept)
            await #expect(throws: KeyMoveError.decisionsKept(kept)) { try await rig.mover.move() }
            #expect(rig.journal.steps.isEmpty)
        }
    }

    @Test("a try that stopped after the addition is finished by the next: no second request, no second addition")
    func resumeAfterTheAddition() async throws {
        let rig = rig(newAlreadyListed: true)
        let outcome = try await rig.mover.move()
        #expect(outcome == .moved)
        #expect(rig.journal.steps == ["stage", "promote", "remove", "deleteEarlier"])
    }

    @Test("a request the node already has is not asked again")
    func requestAlreadyThere() async throws {
        let rig = rig(newAlreadyAsked: true)
        _ = try await rig.mover.move()
        #expect(rig.journal.steps == ["stage", "add", "promote", "remove", "deleteEarlier"])
    }

    @Test("a key that cannot be made stops it, and the earlier key is untouched")
    func cannotMakeKey() async {
        let rig = rig { vault, _ in vault.stageFails = true }
        await #expect(throws: KeyMoveError.cannotMakeKey("no Secure Enclave")) { try await rig.mover.move() }
        #expect(rig.journal.steps == ["stage"])
    }

    @Test("a request the node refuses stops it before any addition")
    func requestRefused() async {
        let rig = rig { _, node in node.requestFails = true }
        await #expect(throws: (any Error).self) { try await rig.mover.move() }
        #expect(rig.journal.steps == ["stage", "request"])
    }

    @Test("when the earlier key cannot sign the addition (Face ID locked out), nothing is promoted, removed or deleted")
    func earlierKeyCannotSign() async {
        let rig = rig { _, node in node.addFails = true }
        await #expect(throws: (any Error).self) { try await rig.mover.move() }
        #expect(rig.journal.steps == ["stage", "request", "add"])
    }

    @Test("the person is told how the move came out, and what the key in use is, for each outcome and each way it stops")
    func words() {
        #expect(Ja.Key.Move.said(.moved) == Ja.Key.Move.moved)
        #expect(Ja.Key.Move.said(.additionNotTaken).contains("いまの鍵を使います"))
        #expect(Ja.Key.Move.said(.movedEarlierKept("x")).contains("前の鍵は一覧に残っています"))
        #expect(KeyMover.said(KeyMoveError.decisionsKept(.kept)) == Ja.Key.Move.decisionsKept)
        #expect(KeyMover.said(KeyMoveError.cannotMakeKey("r")).contains("いまの鍵はそのまま使えます"))
        #expect(KeyMover.said(KeyMoveError.notAsked("r")).contains("続きから進みます"))
    }

    @Test("a promotion that fails removes nothing: the earlier key is still the one in use")
    func promoteFailure() async {
        let rig = rig { vault, _ in vault.promoteFails = true }
        await #expect(throws: (any Error).self) { try await rig.mover.move() }
        #expect(rig.journal.steps == ["stage", "request", "add", "promote"])
    }
}
