import AgencyAPI
import AgencyProtocol
import Foundation
@testable import AgencyModel
import Testing

/// Approving a device in an org where the account has no device yet, from a hardware device the person has in another org of the same node
/// (`POST /api/devices/first`, docs/protocol.md "A first device, from another org's device").
private enum Scene {
    static let own = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32)).publicKey
    static let newKey = Fixture.decode(DeviceRequest.self, "device-request")

    static func device(_ id: String, _ key: String) -> String {
        #"{"addedAt":"2026-11-24T12:00:00Z","id":"\#(id)","label":"x","publicKey":"\#(key)"}"#
    }

    /// `acme` lists this device; `beta` has no device of the account; `gamma` lists only another person's device.
    static func list(beta: Bool = true, gamma: Bool = false, requests: String = "") -> DeviceList {
        var orgs = [#"{"org":"acme","devices":[\#(device("d-own", own.string))]}"#]
        if beta { orgs.append(#"{"org":"beta","devices":[]}"#) }
        if gamma { orgs.append(#"{"org":"gamma","devices":[\#(device("d-other", "p256:other"))]}"#) }
        return try! JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[\#(orgs.joined(separator: ","))],"requests":[\#(requests)]}"#.utf8))
    }
}

private final class Poster: DeviceChangePoster, @unchecked Sendable {
    private let lock = NSLock()
    let devices: DeviceList
    var capabilities: [String]
    var aboutFails: (any Error)?
    var firstResults: [Result<DeviceChangeResult, any Error>] = []
    private var _changes: [SignedDeviceChange] = []
    private var _firsts: [SignedDeviceChange] = []
    private var times = 0

    init(_ devices: DeviceList, capabilities: [String] = ["firstDeviceApproval"]) {
        self.devices = devices
        self.capabilities = capabilities
    }

    var changes: [SignedDeviceChange] { lock.withLock { _changes } }
    var firsts: [SignedDeviceChange] { lock.withLock { _firsts } }

    func me() async throws -> Me { Fixture.decode(Me.self, "me") }
    func about() async throws -> About {
        if let aboutFails { throw aboutFails }
        return About(capabilities: capabilities)
    }
    func devices() async throws -> DeviceList { devices }
    func refreshSession() async throws -> Session {
        try JSONDecoder().decode(Session.self, from: Data(#"{"writeToken":"w","now":"2026-11-24T12:00:00Z"}"#.utf8))
    }
    func nodeNow() async -> Date { lock.withLock { times += 1; return Date(timeIntervalSince1970: 1_795_521_600 + Double(times)) } }
    func submitDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult {
        lock.withLock { _changes.append(change) }
        return DeviceChangeResult(outcome: .applied, message: nil)
    }
    func submitFirstDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult {
        let next = lock.withLock { () -> Result<DeviceChangeResult, any Error> in
            _firsts.append(change)
            return firstResults.isEmpty ? .success(DeviceChangeResult(outcome: .applied, message: nil)) : firstResults.removeFirst()
        }
        return try next.get()
    }
}

/// A signer that counts how many times it was asked to sign.
private final class Signed: DeviceSigner, @unchecked Sendable {
    private let lock = NSLock()
    private var signs = 0
    let inner = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))
    var count: Int { lock.withLock { signs } }
    var publicKey: DevicePublicKey { inner.publicKey }
    var custody: DeviceKeyCustody { .claiming(.hardware, of: publicKey) }
    func sign(_ text: Data, reason: String) async throws -> Data {
        lock.withLock { signs += 1 }
        return try await inner.sign(text, reason: reason)
    }
}

private struct Signer: DeviceSigner {
    let word: Custody
    let inner = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))
    var publicKey: DevicePublicKey { inner.publicKey }
    var custody: DeviceKeyCustody { .claiming(word, of: publicKey) }
    func sign(_ text: Data, reason: String) async throws -> Data { try await inner.sign(text, reason: reason) }
}

@Suite("Approving a first device from another org's hardware device")
struct FirstDeviceApprovalTests {
    private let request = Scene.newKey

    private func sender(_ poster: Poster, keptIn word: Custody = .hardware) -> DeviceChangeSender {
        DeviceChangeSender(poster: poster, signer: Signer(word: word))
    }

    private func sender(_ poster: Poster, signer: Signed) -> DeviceChangeSender { DeviceChangeSender(poster: poster, signer: signer) }

    /// The plan the screen shows for the request from this list and what the node lists.
    private func shown(_ list: DeviceList, offersFirst: Bool = true) -> DeviceFacts.AddPlan {
        DeviceFacts.addPlan(list, key: request.publicKey, ownKey: Scene.own.string, offersFirst: offersFirst)
    }

    private func approve(_ poster: Poster, keptIn word: Custody = .hardware, offersFirst: Bool = true) async throws -> [DeviceChangeResult] {
        try await sender(poster, keptIn: word).approve(request, shown: shown(poster.devices, offersFirst: offersFirst))
    }

    @Test("the plan adds a key to an org with no device through the home node only when it is offered, signed as this device's id in the org that lists it")
    func plan() {
        let list = Scene.list()
        let offered = DeviceFacts.addPlan(list, key: request.publicKey, ownKey: Scene.own.string, offersFirst: true)
        #expect(offered.targets.map(\.org) == ["acme"])
        #expect(offered.firsts == [.init(org: "beta", signer: "d-own")])
        #expect(offered.waits.isEmpty && offered.addsFirst == ["beta"])
        let notOffered = DeviceFacts.addPlan(list, key: request.publicKey, ownKey: Scene.own.string)
        #expect(notOffered.firsts.isEmpty && notOffered.waits == ["beta"])
    }

    @Test("an org that lists another person's device is not one without a device: it waits for a device that is in it")
    func orgWithADevice() {
        let plan = DeviceFacts.addPlan(Scene.list(beta: false, gamma: true), key: request.publicKey, ownKey: Scene.own.string, offersFirst: true)
        #expect(plan.firsts.isEmpty && plan.waits == ["gamma"])
    }

    @Test("a device that is in no org cannot approve a first device: it has no id to sign as")
    func noOwnId() {
        let plan = DeviceFacts.addPlan(Scene.list(), key: request.publicKey, ownKey: "p256:unlisted", offersFirst: true)
        #expect(plan.firsts.isEmpty && plan.targets.isEmpty && plan.waits == ["acme", "beta"] && !plan.canApprove)
    }

    @Test("a plan that only adds a first device can be approved")
    func canApproveFirstOnly() {
        let list = try! JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[{"org":"acme","devices":[\#(Scene.device("d-own", Scene.own.string)),\#(Scene.device(request.deviceId, request.publicKey))]},{"org":"beta","devices":[]}],"requests":[]}"#.utf8))
        let plan = DeviceFacts.addPlan(list, key: request.publicKey, ownKey: Scene.own.string, offersFirst: true)
        #expect(plan.targets.isEmpty && plan.firsts.map(\.org) == ["beta"] && plan.canApprove)
    }

    @Test("a hardware device adds the key to the org that lists it, and to the org without a device through the first-device route")
    func sendsBoth() async throws {
        let poster = Poster(Scene.list())
        let results = try await approve(poster)
        #expect(results.count == 2)
        #expect(poster.changes.map(\.change.org) == ["acme"] && poster.changes.map(\.signer) == ["d-own"])
        #expect(poster.firsts.map(\.change.org) == ["beta"])
        #expect(poster.firsts.map(\.signer) == ["d-own"], "signed as the id it has in the org that lists it")
        let first = try #require(poster.firsts.first)
        guard case .add(let added) = first.change.operation else { Issue.record("not an add"); return }
        #expect(added.id == request.deviceId && added.publicKey == request.publicKey)
        #expect(first.change.account == Fixture.decode(Me.self, "me").account.id)
    }

    @Test("a node that does not list the capability is not sent the first device: the org waits as before")
    func notOffered() async throws {
        let poster = Poster(Scene.list(), capabilities: ["deviceCustody"])
        _ = try await approve(poster, offersFirst: false)
        #expect(poster.firsts.isEmpty && poster.changes.map(\.change.org) == ["acme"])
    }

    @Test("a key that is not kept in hardware does not approve a first device, whatever the node lists", arguments: [Custody.browser, .file])
    func notHardware(word: Custody) async throws {
        let poster = Poster(Scene.list())
        _ = try await approve(poster, keptIn: word, offersFirst: false)
        #expect(poster.firsts.isEmpty && poster.changes.map(\.change.org) == ["acme"])
    }

    @Test("a node that has no about route is taken for one that does not offer it, and any other failure is the failure")
    func aboutFailures() async throws {
        let older = Poster(Scene.list())
        older.aboutFails = NodeError.http(status: 404, message: nil)
        _ = try await approve(older, offersFirst: false)
        #expect(older.firsts.isEmpty)
        let down = Poster(Scene.list())
        down.aboutFails = NodeError.http(status: 502, message: nil)
        await #expect(throws: NodeError.http(status: 502, message: nil)) { _ = try await approve(down) }
        #expect(down.changes.isEmpty && down.firsts.isEmpty, "nothing is signed when it is not known what to sign")
    }

    @Test("with only an org without a device, and no way to approve it, nothing is signed")
    func nowhere() async throws {
        let onlyBeta = try JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[{"org":"beta","devices":[]}],"requests":[]}"#.utf8))
        let poster = Poster(onlyBeta)
        await #expect(throws: DeviceChangeSenderError.nowhereToAdd) { _ = try await approve(poster) }
        #expect(poster.firsts.isEmpty && poster.changes.isEmpty)
    }

    @Test("a refusal of the first-device route is said in the app's words by its status, each of the four the node documents", arguments: [403, 404, 409, 400])
    func refusals(status: Int) async throws {
        let poster = Poster(Scene.list())
        poster.firstResults = [.failure(NodeError.http(status: status, message: "no"))]
        let error = await #expect(throws: DeviceChangePartlyAnswered.self) { _ = try await approve(poster) }
        #expect(error?.answered.count == 1, "the add in acme was answered before")
        #expect(error?.cause as? DeviceChangeSenderError == .firstDeviceRefused(org: "beta", status: status))
        #expect((error?.cause as? DeviceChangeSenderError)?.errorDescription == Ja.Devices.FirstDevice.refused(status: status, org: "beta"))
    }

    @Test("a refusal when nothing was answered before is the refusal itself")
    func refusedAlone() async throws {
        let onlyFirst = try JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[{"org":"acme","devices":[\#(Scene.device("d-own", Scene.own.string)),\#(Scene.device(request.deviceId, request.publicKey))]},{"org":"beta","devices":[]}],"requests":[]}"#.utf8))
        let poster = Poster(onlyFirst)
        poster.firstResults = [.failure(NodeError.http(status: 409, message: "no"))]
        await #expect(throws: DeviceChangeSenderError.firstDeviceRefused(org: "beta", status: 409)) { _ = try await approve(poster) }
    }

    @Test("a status the route does not document, and a failure of the connection, are not turned into a refusal")
    func otherFailures() async throws {
        let onlyFirst = try JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[{"org":"acme","devices":[\#(Scene.device("d-own", Scene.own.string)),\#(Scene.device(request.deviceId, request.publicKey))]},{"org":"beta","devices":[]}],"requests":[]}"#.utf8))
        let busy = Poster(onlyFirst)
        busy.firstResults = [.failure(NodeError.http(status: 503, message: nil))]
        await #expect(throws: NodeError.http(status: 503, message: nil)) { _ = try await approve(busy) }
    }

    @Test("an approval adds the key only to the orgs the screen showed: an org that has no device by the time of the tap is not added to, and nothing is signed")
    func newOrgWithoutDevice() async throws {
        let shownList = Scene.list(beta: false)
        let poster = Poster(Scene.list(beta: true))
        let signed = Signed()
        await #expect(throws: DeviceChangeSenderError.planChanged) {
            _ = try await sender(poster, signer: signed).approve(request, shown: shown(shownList))
        }
        #expect(poster.firsts.isEmpty && poster.changes.isEmpty)
        #expect(signed.count == 0, "no Face ID is asked for what was not shown")
    }

    @Test("an org this device is listed in by the time of the tap, which the screen did not show, is not added to either")
    func newOrgListingTheDevice() async throws {
        let shownList = Scene.list(beta: false)
        let later = try JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[{"org":"acme","devices":[\#(Scene.device("d-own", Scene.own.string))]},{"org":"delta","devices":[\#(Scene.device("d-own", Scene.own.string))]}],"requests":[]}"#.utf8))
        let poster = Poster(later)
        await #expect(throws: DeviceChangeSenderError.planChanged) { _ = try await sender(poster).approve(request, shown: shown(shownList)) }
        #expect(poster.firsts.isEmpty && poster.changes.isEmpty)
    }

    @Test("an org the screen showed that can no longer be added to is no reason to sign for the others: the approval is for what was shown")
    func fewerOrgs() async throws {
        let shownList = Scene.list()
        let later = try JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[{"org":"acme","devices":[\#(Scene.device("d-own", Scene.own.string))]},{"org":"beta","devices":[\#(Scene.device("d-x", "p256:x"))]}],"requests":[]}"#.utf8))
        let poster = Poster(later)
        await #expect(throws: DeviceChangeSenderError.planChanged) { _ = try await sender(poster).approve(request, shown: shown(shownList)) }
        #expect(poster.firsts.isEmpty && poster.changes.isEmpty)
    }

    @Test("an add that no screen showed, as a move of this app's own key makes, never adds a first device, whatever the node lists")
    func addWithoutAScreenAddsNoFirstDevice() async throws {
        let poster = Poster(Scene.list())
        _ = try await sender(poster).add(request, lowering: nil)
        #expect(poster.firsts.isEmpty && poster.changes.map(\.change.org) == ["acme"])
    }

    @Test("the plan that is shown is the one that is sent to, down to the org of each kind")
    func sameOrgsAreSent() async throws {
        let list = Scene.list()
        let poster = Poster(list)
        _ = try await sender(poster).approve(request, shown: shown(list))
        #expect(poster.changes.map(\.change.org) == ["acme"] && poster.firsts.map(\.change.org) == ["beta"])
        #expect(shown(list).addsTheOrgs(of: shown(list)))
        #expect(!shown(list).addsTheOrgs(of: shown(list, offersFirst: false)), "an org added as a first device is not the same as one that waits")
    }

    @Test("the same number of orgs is not the same orgs: an approval for beta is not one for delta")
    func otherOrgSameCount() async throws {
        let shownList = Scene.list(beta: false)
        let later = try JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[{"org":"acme","devices":[\#(Scene.device("d-own", Scene.own.string)),\#(Scene.device(request.deviceId, request.publicKey))]},{"org":"delta","devices":[\#(Scene.device("d-own", Scene.own.string))]}],"requests":[]}"#.utf8))
        let poster = Poster(later)
        await #expect(throws: DeviceChangeSenderError.planChanged) { _ = try await sender(poster).approve(request, shown: shown(shownList)) }
        #expect(poster.firsts.isEmpty && poster.changes.isEmpty)
    }

    @Test("the words of a changed plan say that nothing was signed, and are the error's own")
    func planChangedWords() {
        #expect(DeviceChangeSenderError.planChanged.errorDescription == Ja.Devices.planChanged)
        #expect(Ja.Devices.planChanged.contains("何も署名していません"))
    }

    @Test("each refusal has its own words, and the org is named")
    func refusalWords() {
        let words = [403, 404, 409, 400].map { Ja.Devices.FirstDevice.refused(status: $0, org: "beta") }
        #expect(Set(words).count == 4 && words.allSatisfy { $0.contains("beta") })
        #expect(Ja.Devices.FirstDevice.refused(status: 409, org: "beta").contains("すでに"))
        #expect(Ja.Devices.Plan.firsts(["beta", "gamma"]) == "beta、gamma には、まだブラウザもアプリも追加されていません。承認すると、このアプリの鍵で、最初のブラウザやアプリとして追加されます。")
    }
}

private final class Source: DevicesSource, @unchecked Sendable {
    let list: DeviceList
    let capabilities: [String]
    let aboutFails: Bool
    init(_ list: DeviceList, capabilities: [String], aboutFails: Bool = false) {
        self.list = list
        self.capabilities = capabilities
        self.aboutFails = aboutFails
    }
    func devices() async throws -> DeviceList { list }
    func heldChanges() async throws -> [RootChangeRef] { [] }
    func about() async throws -> About {
        if aboutFails { throw NodeError.http(status: 502, message: nil) }
        return About(capabilities: capabilities)
    }
}

private struct Adder: DeviceApprover {
    func approve(_ request: DeviceRequest, shown: DeviceFacts.AddPlan) async throws -> [DeviceChangeResult] { [] }
}

@MainActor
@Suite("Devices screen: what approving does for a first device")
struct FirstDevicePlanStoreTests {
    private func plan(capabilities: [String], inHardware: Bool, aboutFails: Bool = false) async throws -> DeviceFacts.AddPlan? {
        let request = Scene.newKey
        let list = Scene.list(requests: String(decoding: try Fixture.data("device-request"), as: UTF8.self))
        let store = DevicesStore(
            source: Source(list, capabilities: capabilities, aboutFails: aboutFails), adder: Adder(), ownKey: Scene.own, isKeyInHardware: inHardware
        )
        await store.refresh()
        return store.plans[request.publicKey]
    }

    @Test("the plan says a first device is added when the node offers it and this key is in hardware")
    func offered() async throws {
        let plan = try #require(try await plan(capabilities: ["firstDeviceApproval"], inHardware: true))
        #expect(plan.addsFirst == ["beta"] && plan.waits.isEmpty)
    }

    @Test("it does not when the node does not list it, or the key is not in hardware, or the node could not say")
    func notOffered() async throws {
        let missing = try #require(try await plan(capabilities: [], inHardware: true))
        #expect(missing.addsFirst.isEmpty && missing.waits == ["beta"])
        let soft = try #require(try await plan(capabilities: ["firstDeviceApproval"], inHardware: false))
        #expect(soft.addsFirst.isEmpty && soft.waits == ["beta"])
        let unknown = try #require(try await plan(capabilities: ["firstDeviceApproval"], inHardware: true, aboutFails: true))
        #expect(unknown.addsFirst.isEmpty && unknown.waits == ["beta"], "a node that cannot say is not taken for one that offers it")
    }
}
