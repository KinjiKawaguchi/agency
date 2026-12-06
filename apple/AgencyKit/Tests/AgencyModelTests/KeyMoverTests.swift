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
    /// What signing the addition throws, when it is set: what the signer says of a key that could not sign.
    var addError: (any Error)?
    var removeFails = false
    var requestFails = false
    /// Whether the node makes a removal at once; when not, it answers 2xx and holds it, as for the root's presence.
    var takesRemovals = true
    /// When set, the node makes the removal in this org only.
    var removesOnlyIn: String?
    /// When set, the list leaves this org out once a removal has been sent, as a node does for an org it cannot read.
    var omitsOrgAfterRemove: String?
    /// When set, the list leaves this org out once the earlier key's addition has been sent.
    var omitsOrgAfterAdd: String?
    private var hasRemoved = false
    private var hasAdded = false
    /// When set, the list cannot be read once a removal has been sent.
    var listFailsAfterRemove = false
    /// Other devices' requests that wait on the node, listed before the new key's own.
    var otherRequests = 0
    /// A node that answers the new key's request and then does not list it.
    var forgetsTheNewKeysRequest = false
    /// The keys of the requests the earlier key was asked to add.
    private(set) var addedKeys: [String] = []
    private var listFailing = false

    init(
        journal: Journal, earlier: String, new: String, orgs: [String], newAlreadyListed: Bool = false, newAlreadyAsked: Bool = false, earlierListed: Bool = true
    ) {
        self.journal = journal
        self.earlier = earlier
        self.new = new
        self.orgs = Dictionary(uniqueKeysWithValues: orgs.map { org in
            (org, (earlierListed ? [("d-earlier", earlier)] : []) + [("d-other", "other-key")] + (newAlreadyListed ? [("d-new", new)] : []))
        })
        requested = newAlreadyAsked
    }

    func listedKeys(in org: String) -> [String] { lock.withLock { orgs[org]?.map(\.key) ?? [] } }

    func devices() async throws -> DeviceList {
        if lock.withLock({ listFailing }) { throw Failure(description: "the node cannot be reached") }
        return lock.withLock {
            let left = orgs.filter { org, _ in !(hasRemoved && org == omitsOrgAfterRemove) && !(hasAdded && org == omitsOrgAfterAdd) }
            let parts = left.sorted { $0.key < $1.key }.map { org, devices in
                let items = devices.map { #"{"addedAt":"2026-11-24T12:00:00Z","id":"\#($0.id)","label":"iPhone","publicKey":"\#($0.key)"}"# }
                return #"{"org":"\#(org)","devices":[\#(items.joined(separator: ","))]}"#
            }
            let others = (0..<otherRequests).map {
                #"{"deviceId":"d-x\#($0)","label":"iPad","pairingCode":"b652-124a-fda7","publicKey":"x-key-\#($0)","requestedAt":"2026-11-24T12:00:00Z"}"#
            }
            let own = requested ? [#"{"deviceId":"d-new","label":"iPhone","pairingCode":"a652-124a-fda7","publicKey":"\#(new)","requestedAt":"2026-11-24T12:00:00Z"}"#] : []
            let request = others + own
            let json = #"{"orgs":[\#(parts.joined(separator: ","))],"requests":[\#(request.joined(separator: ","))]}"#
            return try! JSONDecoder().decode(DeviceList.self, from: Data(json.utf8))
        }
    }

    func about() async throws -> About { About(capabilities: []) }

    func requestDevice(label: String, publicKey: String, custody: Custody?) async throws -> DeviceRequest {
        journal.add("request")
        if requestFails { throw Failure(description: "the node refused the request") }
        lock.withLock { requested = !forgetsTheNewKeysRequest }
        return Fixture.decode(DeviceRequest.self, "device-request")
    }

    func add(_ request: DeviceRequest) async throws -> [DeviceChangeResult] {
        journal.add("add")
        lock.withLock { addedKeys.append(request.publicKey) }
        if addFails { throw Failure(description: "Face ID is locked out") }
        if let addError { throw addError }
        lock.withLock { hasAdded = true }
        if takesAdditions {
            lock.withLock { for org in orgs.keys where addsOnlyIn == nil || org == addsOnlyIn { orgs[org]?.append(("d-new", new)) } }
        }
        return []
    }

    func remove(_ plan: DeviceRemovalPlan) async throws -> [DeviceChangeResult] {
        journal.add("remove")
        if removeFails { throw Failure(description: "the sign-in ended") }
        lock.withLock {
            if takesRemovals {
                for target in plan.targets where removesOnlyIn == nil || target.org == removesOnlyIn { orgs[target.org]?.removeAll { $0.id == target.deviceID } }
            }
            hasRemoved = true
            if listFailsAfterRemove { listFailing = true }
        }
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
        orgs: [String] = ["acme"], newAlreadyListed: Bool = false, newAlreadyAsked: Bool = false, earlierListed: Bool = true, kept: KeptDecisions = .noneKept,
        configure: (FakeVault, FakeNode) -> Void = { _, _ in }
    ) -> Rig {
        let journal = Journal()
        let vault = FakeVault(journal: journal, signer: newSigner)
        let node = FakeNode(
            journal: journal, earlier: earlierSigner.publicKey.string, new: newSigner.publicKey.string, orgs: orgs,
            newAlreadyListed: newAlreadyListed, newAlreadyAsked: newAlreadyAsked, earlierListed: earlierListed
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

    @Test("a locked biometry on the earlier key is said in the signer's words, nothing is promoted or deleted, and the next try finishes the move")
    func lockedEarlierKeyIsResumable() async throws {
        let rig = rig { _, node in node.addError = SigningFailure.biometryLocked(.faceID, .iPhone) }
        do { _ = try await rig.mover.move(); Issue.record("a locked earlier key moved") } catch {
            let said = KeyMover.said(error)
            #expect(said?.hasPrefix(Ja.Failure.biometryLocked(biometry: "Face ID", device: "iPhone")) == true, "the signer's own words come first")
            #expect(said?.hasSuffix(Ja.Key.Move.fromAnother("a652-124a-fda7")) == true, "then the new key's code, to add it from another device or at the node")
        }
        #expect(rig.journal.steps == ["stage", "request", "add"], "nothing is promoted, removed or deleted")
        rig.node.addError = nil
        #expect(try await rig.mover.move() == .moved)
        #expect(Array(rig.journal.steps.suffix(4)) == ["add", "promote", "remove", "deleteEarlier"])
    }

    @Test("a locked earlier key leaves the new key's request at the node, and the person is told its code and the two ways to add it without the earlier key")
    func lockedEarlierKeyShowsTheCode() async {
        let rig = rig { _, node in node.addError = SigningFailure.biometryLocked(.faceID, .iPhone) }
        do { _ = try await rig.mover.move(); Issue.record("moved") } catch KeyMoveError.earlierCannotSign(_, let code) {
            #expect(code == "a652-124a-fda7")
        } catch { Issue.record("another error: \(error)") }
        #expect(Ja.Key.Move.fromAnother("a652-124a-fda7").contains("a652-124a-fda7") && Ja.Key.Move.fromAnother("x").contains("agency device-add"))
    }

    @Test("a cancelled confirmation of the earlier key is no failure and says nothing, and keeps everything")
    func cancelledEarlierKeySaysNothing() async {
        let rig = rig { _, node in node.addError = SigningFailure.cancelled }
        do { _ = try await rig.mover.move(); Issue.record("a cancelled move finished") } catch {
            #expect(KeyMover.said(error) == nil)
        }
        #expect(rig.journal.steps == ["stage", "request", "add"])
    }

    @Test("a removal the node answered and holds (for the root's presence) is not a removal: the earlier key is still listed, so its handle stays")
    func heldRemovalKeepsTheHandle() async throws {
        let rig = rig { _, node in node.takesRemovals = false }
        let outcome = try await rig.mover.move()
        #expect(outcome == .movedEarlierKept(Ja.Key.Move.removalNotTaken))
        #expect(rig.journal.steps == ["stage", "request", "add", "promote", "remove"])
        #expect(rig.node.listedKeys(in: "acme").contains(earlierSigner.publicKey.string))
    }

    @Test("a removal the node made in one org and not in the other leaves the earlier key listed in the other, so its handle stays")
    func removalInOneOrgKeepsTheHandle() async throws {
        let rig = rig(orgs: ["acme", "beta"]) { _, node in node.removesOnlyIn = "acme" }
        let outcome = try await rig.mover.move()
        #expect(outcome == .movedEarlierKept(Ja.Key.Move.removalNotTaken))
        #expect(!rig.journal.steps.contains("deleteEarlier"))
        #expect(rig.node.listedKeys(in: "beta").contains(earlierSigner.publicKey.string))
    }

    @Test("a list that leaves an org out after the removal is no proof of that org: the removal was taken in one and held in the other, and the handle stays")
    func listWithoutAnOrgKeepsTheHandle() async throws {
        let rig = rig(orgs: ["acme", "beta"]) { _, node in
            node.removesOnlyIn = "acme"
            node.omitsOrgAfterRemove = "beta"
        }
        let outcome = try await rig.mover.move()
        #expect(outcome == .movedEarlierKept(Ja.Key.Move.orgNotRead))
        #expect(!rig.journal.steps.contains("deleteEarlier"))
        #expect(rig.node.listedKeys(in: "beta").contains(earlierSigner.publicKey.string))
    }

    @Test("a list that leaves an org out after the addition does not say the new key is where the earlier one is: the earlier key stays in use")
    func listWithoutAnOrgIsNotATakenAddition() async throws {
        let rig = rig(orgs: ["acme", "beta"]) { _, node in
            node.addsOnlyIn = "acme"
            node.omitsOrgAfterAdd = "beta"
        }
        let outcome = try await rig.mover.move()
        #expect(outcome == .additionNotTaken)
        #expect(rig.journal.steps == ["stage", "request", "add"])
    }

    @Test("an org that the list leaves out and that did not list the earlier key at the start does not stop the move")
    func anOrgOutsideTheStartIsNotHeldAgainst() async throws {
        let rig = rig(orgs: ["acme", "beta"]) { _, node in node.omitsOrgAfterRemove = "other" }
        let outcome = try await rig.mover.move()
        #expect(outcome == .moved)
    }

    @Test("a list that cannot be read after the removal is no proof that it was made: the handle stays")
    func unreadableListKeepsTheHandle() async throws {
        let rig = rig { _, node in node.listFailsAfterRemove = true }
        let outcome = try await rig.mover.move()
        guard case .movedEarlierKept = outcome else { Issue.record("should say the earlier key is kept: \(outcome)"); return }
        #expect(!rig.journal.steps.contains("deleteEarlier"))
    }

    @Test("an earlier key that another device or the terminal has already removed from the node needs no removal: the new key is promoted and the handle goes")
    func earlierKeyAlreadyRemoved() async throws {
        let rig = rig(newAlreadyListed: true, earlierListed: false)
        let outcome = try await rig.mover.move()
        #expect(outcome == .moved)
        #expect(rig.journal.steps == ["stage", "promote", "deleteEarlier"])
    }

    @Test("the earlier key adds the staged key and no other pending request, whatever their order")
    func addsOnlyTheStagedKey() async throws {
        let rig = rig(newAlreadyAsked: true) { _, node in node.otherRequests = 2 }
        _ = try await rig.mover.move()
        #expect(rig.node.addedKeys == [newSigner.publicKey.string])
    }

    @Test("with only other devices' requests waiting, nothing is added: there is no request of the staged key")
    func noRequestOfTheStagedKey() async {
        let rig = rig { _, node in
            node.otherRequests = 2
            node.forgetsTheNewKeysRequest = true
        }
        await #expect(throws: KeyMoveError.notAsked(Ja.Key.Move.noRequest)) { try await rig.mover.move() }
        #expect(rig.node.addedKeys.isEmpty)
    }

    @Test("the person is told how the move came out, and what the key in use is, for each outcome and each way it stops")
    func words() {
        #expect(Ja.Key.Move.said(.moved) == Ja.Key.Move.moved)
        #expect(Ja.Key.Move.said(.additionNotTaken).contains("いまの鍵を使います"))
        #expect(Ja.Key.Move.said(.movedEarlierKept("x")).contains("前の鍵は一覧に残っています"))
        #expect(KeyMover.said(KeyMoveError.decisionsKept(.kept)) == Ja.Key.Move.decisionsKept)
        #expect(KeyMover.said(KeyMoveError.cannotMakeKey("r"))?.contains("いまの鍵はそのまま使えます") == true)
        #expect(KeyMover.said(KeyMoveError.notAsked("r"))?.contains("続きから進みます") == true)
    }

    @Test("a promotion that fails removes nothing: the earlier key is still the one in use")
    func promoteFailure() async {
        let rig = rig { vault, _ in vault.promoteFails = true }
        await #expect(throws: (any Error).self) { try await rig.mover.move() }
        #expect(rig.journal.steps == ["stage", "request", "add", "promote"])
    }
}
