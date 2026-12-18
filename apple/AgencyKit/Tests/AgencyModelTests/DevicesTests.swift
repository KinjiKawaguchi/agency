@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

private func list(_ json: String) -> DeviceList { try! JSONDecoder().decode(DeviceList.self, from: Data(json.utf8)) }

/// The plan the store holds for the request, as the card that shows it would pass it.
@MainActor
private func shown(_ store: DevicesStore, _ request: DeviceRequest) -> DeviceFacts.AddPlan { store.plans[request.publicKey]! }

private func device(_ id: String, _ key: String, label: String = "x", at: String = "2026-11-24T12:00:00Z") -> String {
    #"{"addedAt":"\#(at)","id":"\#(id)","label":"\#(label)","publicKey":"\#(key)"}"#
}

private func request(_ id: String, _ code: String, _ key: String, label: String = "iPhone") -> String {
    #"{"deviceId":"\#(id)","label":"\#(label)","pairingCode":"\#(code)","publicKey":"\#(key)","requestedAt":"2026-11-24T12:00:00Z"}"#
}

@Suite("DeviceFacts")
struct DeviceFactsTests {
    @Test("the id a key has in an org, only where it was added")
    func idInOrg() {
        let devices = list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-1", "K1"))]},{"org":"beta","devices":[\#(device("d-2", "K2"))]}],"requests":[]}"#)
        #expect(DeviceFacts.deviceID(in: devices, key: "K1", org: "acme") == "d-1")
        #expect(DeviceFacts.deviceID(in: devices, key: "K1", org: "beta") == nil)
        #expect(DeviceFacts.deviceID(in: devices, key: "K1", org: "nope") == nil)
    }

    @Test("the orgs that lack a key")
    func lacking() {
        let devices = list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-1", "K1"))]},{"org":"beta","devices":[]}],"requests":[]}"#)
        #expect(DeviceFacts.orgsLacking(devices, key: "K1") == ["beta"])
        #expect(DeviceFacts.orgsLacking(devices, key: "K9") == ["acme", "beta"])
    }

    @Test("requests of other devices leave out this phone's own")
    func fromOthers() {
        let devices = list(#"{"orgs":[],"requests":[\#(request("d-a", "a", "K1")),\#(request("d-b", "b", "K2"))]}"#)
        #expect(DeviceFacts.requestsFromOthers(devices, ownKey: "K1").map(\.deviceId) == ["d-b"])
    }

    @Test("one row for a device in several orgs, the newest first, this phone marked")
    func rows() {
        let devices = list("""
        {"orgs":[{"org":"acme","devices":[\(device("d-1", "K1", label: "Laptop", at: "2026-11-23T12:00:00Z")),\(device("d-2", "K2", label: "iPhone", at: "2026-11-24T12:00:00Z"))]},
        {"org":"beta","devices":[\(device("d-2", "K2", label: "iPhone", at: "2026-11-24T12:00:00Z"))]}],"requests":[]}
        """)
        let rows = DeviceFacts.rows(devices, ownKey: "K2")
        #expect(rows.map(\.id) == ["d-2", "d-1"])
        #expect(rows[0].orgs == ["acme", "beta"])
        #expect(rows[0].isThisPhone && !rows[1].isThisPhone)
        #expect(rows[1].label == "Laptop")
    }

    @Test("the row of the key this app had before it was moved is named while the node lists it, and only that row")
    func earlierKeyRow() {
        let devices = list("""
        {"orgs":[{"org":"acme","devices":[\(device("d-1", "K1", label: "iPhone", at: "2026-11-23T12:00:00Z")),\(device("d-2", "K2", label: "iPhone", at: "2026-11-24T12:00:00Z")),\(device("d-3", "K3", label: "Laptop", at: "2026-11-22T12:00:00Z"))]}],"requests":[]}
        """)
        let rows = DeviceFacts.rows(devices, ownKey: "K2", earlierKey: "K1")
        #expect(rows.filter(\.isEarlierKey).map(\.id) == ["d-1"])
        #expect(rows.first { $0.isThisPhone }?.isEarlierKey == false)
        #expect(DeviceFacts.rows(devices, ownKey: "K2").allSatisfy { !$0.isEarlierKey }, "with no earlier handle kept, no row is named")
        #expect(DeviceFacts.rows(devices, ownKey: "K2", earlierKey: "gone").allSatisfy { !$0.isEarlierKey }, "a key the node does not list names nothing")
    }

    @Test("a request for a key that is in some orgs: this device adds it where it is a device and the key lacks it, and the rest wait")
    func addPlan() {
        let devices = list("""
        {"orgs":[{"org":"acme","devices":[\(device("d-o-acme", "OWN")),\(device("d-k", "K"))]},
        {"org":"beta","devices":[\(device("d-o-beta", "OWN"))]},{"org":"gamma","devices":[\(device("d-o-gamma", "OWN"))]},
        {"org":"delta","devices":[\(device("d-x", "other"))]}],"requests":[]}
        """)
        let plan = DeviceFacts.addPlan(devices, key: "K", ownKey: "OWN")
        #expect(plan.adds == ["beta", "gamma"])
        #expect(plan.targets.map(\.signer) == ["d-o-beta", "d-o-gamma"])
        #expect(plan.waits == ["delta"])
        #expect(plan.canApprove)
    }

    @Test("a key that is in every org has nothing to add and nothing to wait for; a device in none of the lacking orgs cannot approve")
    func addPlanEnds() {
        let everywhere = list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-o", "OWN")),\#(device("d-k", "K"))]},{"org":"beta","devices":[\#(device("d-k", "K"))]}],"requests":[]}"#)
        let none = DeviceFacts.addPlan(everywhere, key: "K", ownKey: "OWN")
        #expect(none.adds.isEmpty && none.waits.isEmpty && !none.canApprove)
        let elsewhere = list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-k", "K"))]},{"org":"beta","devices":[\#(device("d-x", "other"))]}],"requests":[]}"#)
        let cannot = DeviceFacts.addPlan(elsewhere, key: "K", ownKey: "OWN")
        #expect(cannot.adds.isEmpty && cannot.waits == ["beta"] && !cannot.canApprove)
    }

    @Test("the node's real list reads")
    func fixture() {
        let devices = Fixture.decode(DeviceList.self, "device-list")
        #expect(DeviceFacts.rows(devices, ownKey: "other").map(\.id) == ["d-dbc298251c51"])
        #expect(DeviceFacts.requestsFromOthers(devices, ownKey: "other").count == 1)
    }
}

private final class FakePoster: DeviceChangePoster, @unchecked Sendable {
    private let lock = NSLock()
    var devices: DeviceList
    var result: Result<DeviceChangeResult, Error> = .success(DeviceChangeResult(outcome: .applied, message: nil))
    /// What the next submissions answer, one each, before `result` is used.
    var queue: [Result<DeviceChangeResult, Error>] = []
    /// What the node lists of itself.
    var capabilities: [String] = []
    private var _submitted: [SignedDeviceChange] = []
    private var _firsts: [SignedDeviceChange] = []
    private var _calls: [String] = []
    private var times = 0

    init(devices: DeviceList) { self.devices = devices }

    /// What went to `POST /api/devices/first`.
    var firsts: [SignedDeviceChange] { lock.withLock { _firsts } }
    func about() async throws -> About { About(capabilities: capabilities) }
    func submitFirstDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult {
        let next = lock.withLock { () -> Result<DeviceChangeResult, Error> in
            _firsts.append(change)
            return queue.isEmpty ? result : queue.removeFirst()
        }
        return try next.get()
    }

    var submitted: [SignedDeviceChange] { lock.withLock { _submitted } }
    var calls: [String] { lock.withLock { _calls } }

    func me() async throws -> Me { Fixture.decode(Me.self, "me") }
    func devices() async throws -> DeviceList { lock.withLock { _calls.append("devices") }; return devices }
    func refreshSession() async throws -> Session {
        lock.withLock { _calls.append("session") }
        return try JSONDecoder().decode(Session.self, from: Data(#"{"writeToken":"w","now":"2026-11-24T12:00:00Z"}"#.utf8))
    }
    func nodeNow() async -> Date {
        lock.withLock { times += 1; return Date(timeIntervalSince1970: 1_795_521_600 + Double(times)) }
    }
    func submitDeviceChange(_ change: SignedDeviceChange) async throws -> DeviceChangeResult {
        let next = lock.withLock { () -> Result<DeviceChangeResult, Error> in
            _submitted.append(change)
            return queue.isEmpty ? result : queue.removeFirst()
        }
        return try next.get()
    }
}

private final class RecordingSigner: DeviceSigner, @unchecked Sendable {
    var custody: DeviceKeyCustody { .claiming(.hardware, of: publicKey) }
    let inner = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32))
    private let lock = NSLock()
    private var _reasons: [String] = []
    var publicKey: DevicePublicKey { inner.publicKey }
    var reasons: [String] { lock.withLock { _reasons } }
    func sign(_ text: Data, reason: String) async throws -> Data {
        lock.withLock { _reasons.append(reason) }
        return try await inner.sign(text, reason: reason)
    }
}

@Suite("DeviceChangeSender")
struct DeviceChangeSenderTests {
    private let signer = RecordingSigner()
    // A real request: the key, and the id and code its fingerprint makes.
    private let newKey = Fixture.decode(DeviceRequest.self, "device-request")

    private var own: String { signer.publicKey.string }

    private func devices(_ orgs: String) -> DeviceList { list(#"{"orgs":[\#(orgs)],"requests":[]}"#) }

    private func sender(_ poster: FakePoster) -> DeviceChangeSender { DeviceChangeSender(poster: poster, signer: signer) }

    @Test("the fixture's request is a real one: its id and code are the key's")
    func fixtureIsReal() throws {
        let key = try DevicePublicKey(string: newKey.publicKey)
        #expect(newKey.deviceId == key.fingerprint.deviceID)
        #expect(newKey.pairingCode == key.fingerprint.pairingCode)
    }

    private func requestStating(custody: String?) throws -> DeviceRequest {
        var object = try #require(JSONSerialization.jsonObject(with: Fixture.data("device-request")) as? [String: Any])
        if let custody { object["custody"] = custody }
        return try JSONDecoder().decode(DeviceRequest.self, from: JSONSerialization.data(withJSONObject: object))
    }

    private func added(by poster: FakePoster) throws -> DeviceChange.NewDevice {
        guard case .add(let device) = try #require(poster.submitted.first).change.operation else { throw DeviceChangeSenderError.malformedRequest }
        return device
    }

    @Test("a device that says where its key is kept is added with that custody signed in, whichever it is", arguments: [Custody.hardware, .browser, .file])
    func signsTheStatedCustody(custody: Custody) async throws {
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-a652124afda7", own, label: "iPhone"))]}"#))
        _ = try await sender(poster).add(try requestStating(custody: custody.rawValue))
        #expect(try added(by: poster).custody == custody)
        let body = String(decoding: try CanonicalJSON.encode(try #require(poster.submitted.first).change.json).utf8, as: UTF8.self)
        #expect(body.contains(#""custody":"\#(custody.rawValue)""#), "it is in the signed body, inside the device")
    }

    @Test("the approver may lower what the device asked for and never raise it: the custody signed is the lower of the two", arguments: [
        (Custody.hardware, Custody?.none, Custody?.some(.hardware)),
        (.hardware, .hardware, .hardware), (.hardware, .browser, .browser), (.hardware, .file, .file),
        (.browser, nil, .browser), (.browser, .browser, .browser), (.browser, .file, .file), (.browser, .hardware, .browser),
        (.file, nil, .file), (.file, .file, .file), (.file, .browser, .file), (.file, .hardware, .file),
    ] as [(Custody, Custody?, Custody?)])
    func lowersNeverRaises(requested: Custody, lowered: Custody?, signed: Custody?) throws {
        #expect(try CustodyRule.toSign(requested: requested, lowered: lowered) == signed)
    }

    @Test("a request that said nothing is signed with no custody, whatever the approver would lower it to or raise it to")
    func nothingRequested() throws {
        for lowered in [nil, Custody.file, .browser, .hardware] {
            #expect(try CustodyRule.toSign(requested: nil, lowered: lowered) == nil, "a custody is never made up for a device that said none")
        }
    }

    @Test("a word this app does not know is refused whether the device asked for it or the approver chose it")
    func unknownRefused() {
        #expect(throws: DeviceChangeSenderError.unknownCustody) { try CustodyRule.toSign(requested: .unknown) }
        #expect(throws: DeviceChangeSenderError.unknownCustody) { try CustodyRule.toSign(requested: .hardware, lowered: .unknown) }
        #expect(throws: DeviceChangeSenderError.unknownCustody) { try CustodyRule.toSign(requested: nil, lowered: .unknown) }
    }

    @Test("an approver that lowers a claim signs the lower custody, and one that asks for more than was claimed signs what was claimed")
    func senderLowers() async throws {
        let lowered = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-a652124afda7", own, label: "iPhone"))]}"#))
        _ = try await sender(lowered).add(try requestStating(custody: "hardware"), lowering: .browser)
        #expect(try added(by: lowered).custody == .browser)
        let raised = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-a652124afda7", own, label: "iPhone"))]}"#))
        _ = try await sender(raised).add(try requestStating(custody: "browser"), lowering: .hardware)
        #expect(try added(by: raised).custody == .browser, "a request that claimed a browser is never signed as hardware")
    }

    @Test("the approver is told what the device says of its key as its word, which Agency cannot check, and when it said nothing")
    func claimWords() throws {
        #expect(try requestStating(custody: "hardware").custodyClaim == "追加を求めているブラウザやアプリは、鍵を「ハードウェア」に保管していると言っています。Agency にはこれを確かめられません。")
        #expect(try requestStating(custody: "browser").custodyClaim == "追加を求めているブラウザやアプリは、鍵を「ブラウザ」に保管していると言っています。Agency にはこれを確かめられません。")
        #expect(try requestStating(custody: "file").custodyClaim == "追加を求めているブラウザやアプリは、鍵を「ファイル」に保管していると言っています。Agency にはこれを確かめられません。")
        #expect(try requestStating(custody: nil).custodyClaim == "追加を求めているブラウザやアプリは、鍵の保管場所を知らせていません。ファイルの鍵として扱います。")
        #expect(try requestStating(custody: "tpm").custodyClaim == "追加を求めているブラウザやアプリは、このアプリが知らない鍵の保管場所を知らせました。このアプリでは承認できません。")
        #expect([Custody.hardware, .browser, .file].map(Ja.Devices.custodyName) == ["ハードウェア", "ブラウザ", "ファイル"])
    }

    private func requestVia(_ via: String?) throws -> DeviceRequest {
        var object = try #require(JSONSerialization.jsonObject(with: Fixture.data("device-request")) as? [String: Any])
        if let via { object["via"] = try JSONSerialization.jsonObject(with: Data(via.utf8)) } else { object["via"] = nil }
        return try JSONDecoder().decode(DeviceRequest.self, from: JSONSerialization.data(withJSONObject: object))
    }

    @Test("the approver is told how the request reached the node, plainly for a local one, and when the node did not record it")
    func viaWords() throws {
        #expect(try requestVia(#"{"kind":"access","email":"alice@example.com"}"#).viaWords == "このリクエストは、Access のサインイン（alice@example.com）で届きました。")
        #expect(try requestVia(#"{"kind":"oidc","subject":"sub-1"}"#).viaWords == "このリクエストは、OIDC のサインイン（sub-1）で届きました。")
        #expect(try requestVia(#"{"kind":"local"}"#).viaWords == "このリクエストは、ノードのあるマシンから、サインインなしで直接届きました。")
        #expect(try requestVia(nil).viaWords == "このリクエストがどう届いたかは、記録されていません。")
        #expect(try requestVia(#"{"kind":"saml","email":"x@example.com"}"#).viaWords == "このリクエストがどう届いたかは、このアプリが知らない形です。", "no address of a kind it does not know")
        #expect(try requestVia(#"{"kind":"access"}"#).viaWords == "このリクエストは、Access のサインインで届きました。", "an address that is not there is not made up")
        #expect(try requestVia(#"{"kind":"oidc"}"#).viaWords == "このリクエストは、OIDC のサインインで届きました。")
    }

    @Test("a device that says nothing is added with no custody: the node counts it as a file, and this app does not make one up")
    func signsNoCustodyForNone() async throws {
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-a652124afda7", own, label: "iPhone"))]}"#))
        _ = try await sender(poster).add(try requestStating(custody: nil))
        #expect(try added(by: poster).custody == nil)
        let body = String(decoding: try CanonicalJSON.encode(try #require(poster.submitted.first).change.json).utf8, as: UTF8.self)
        #expect(!body.contains("custody"))
    }

    @Test("a custody this app does not know is not signed: the add is refused before anyone is asked for Face ID, and nothing is sent")
    func refusesAnUnknownCustody() async throws {
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-a652124afda7", own, label: "iPhone"))]}"#))
        await #expect(throws: DeviceChangeSenderError.unknownCustody) { _ = try await sender(poster).add(try requestStating(custody: "tpm")) }
        #expect(poster.submitted.isEmpty && signer.reasons.isEmpty, "nothing was signed or sent")
        #expect(Ja.Devices.unknownCustody == "追加を求めたブラウザやアプリが知らせた鍵の保管場所を、このアプリは知りません。アプリを更新してから、もう一度承認してください。")
        #expect(DeviceChangeSenderError.unknownCustody.errorDescription == Ja.Devices.unknownCustody)
    }

    @Test("what is signed is the label the node gave, never the shown one: the request is added with its label as it was written, and the person is asked about the shown one")
    func signsTheRawLabel() async throws {
        let raw = "iPhone\u{202E} of Erin"
        var object = try #require(JSONSerialization.jsonObject(with: Fixture.data("device-request")) as? [String: Any])
        object["label"] = raw
        let request = try JSONDecoder().decode(DeviceRequest.self, from: JSONSerialization.data(withJSONObject: object))
        #expect(request.label == "iPhone? of Erin" && request.rawLabel == raw)
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-a652124afda7", own, label: "iPhone"))]}"#))
        _ = try await sender(poster).add(request)
        guard case .add(let added) = try #require(poster.submitted.first).change.operation else { Issue.record("should be an add"); return }
        #expect(added.label == raw, "the signature covers the bytes the node wrote")
        #expect(signer.reasons == ["ブラウザやアプリを追加する: iPhone? of Erin"], "what the person reads is the shown label")
    }

    @Test("an add is signed by this device as its id in the org, and the signature verifies over the device text")
    func adds() async throws {
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-a652124afda7", own, label: "iPhone"))]}"#))
        let results = try await sender(poster).add(newKey)
        #expect(results == [DeviceChangeResult(outcome: .applied, message: nil)])
        let sent = try #require(poster.submitted.first)
        #expect(sent.signer == "d-a652124afda7")
        #expect(sent.change.org == "acme" && sent.change.account == "alice")
        guard case .add(let added) = sent.change.operation else { Issue.record("should be an add"); return }
        #expect(added.id == newKey.deviceId && added.label == "iPhone" && added.publicKey == newKey.publicKey)
        let text = try signedText(kind: .device, body: sent.change.json)
        #expect(signer.publicKey.verifies(try #require(Data(base64Encoded: sent.signature)), over: text))
        #expect(signer.reasons == ["ブラウザやアプリを追加する: iPhone"])
        #expect(poster.calls.first == "session")
    }

    @Test("each org that lacks the new device and holds this one gets its own signed change")
    func severalOrgs() async throws {
        let poster = FakePoster(devices: devices("""
        {"org":"acme","devices":[\(device("d-own-acme", own))]},
        {"org":"beta","devices":[\(device("d-own-beta", own)),\(device(newKey.deviceId, newKey.publicKey))]},
        {"org":"gamma","devices":[\(device("d-own-gamma", own))]},
        {"org":"delta","devices":[]}
        """))
        let results = try await sender(poster).add(newKey)
        #expect(results.count == 2)
        #expect(poster.submitted.map(\.change.org) == ["acme", "gamma"])
        #expect(poster.submitted.map(\.signer) == ["d-own-acme", "d-own-gamma"])
        #expect(signer.reasons.count == 2)
        // Each change has its own time from the node.
        #expect(Set(poster.submitted.map(\.change.at)).count == 2)
    }

    @Test("a request that is partly approved adds the key only to the orgs that still lack it")
    func remainder() async throws {
        let poster = FakePoster(devices: devices("""
        {"org":"acme","devices":[\(device("d-own-acme", own)),\(device(newKey.deviceId, newKey.publicKey))]},
        {"org":"beta","devices":[\(device("d-own-beta", own))]},
        {"org":"gamma","devices":[\(device("d-other", "someone-else"))]}
        """))
        let results = try await sender(poster).add(newKey)
        #expect(results.count == 1)
        #expect(poster.submitted.map(\.change.org) == ["beta"])
        #expect(poster.submitted.map(\.signer) == ["d-own-beta"])
    }

    @Test("with no org to add it to, nothing is signed")
    func nowhere() async throws {
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-x", "someone-else"))]}"#))
        await #expect(throws: DeviceChangeSenderError.nowhereToAdd) { try await sender(poster).add(newKey) }
        #expect(signer.reasons.isEmpty && poster.submitted.isEmpty)
        let already = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-own", own)),\#(device(newKey.deviceId, newKey.publicKey))]}"#))
        await #expect(throws: DeviceChangeSenderError.nowhereToAdd) { try await sender(already).add(newKey) }
    }

    @Test("a code the node showed that is not the key's is refused before anyone is asked")
    func codeMismatch() async throws {
        let lying = try JSONDecoder().decode(DeviceRequest.self, from: Data(request(newKey.deviceId, "0000-0000-0000", newKey.publicKey).utf8))
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-own", own))]}"#))
        await #expect(throws: DeviceChangeSenderError.codeMismatch) { try await sender(poster).add(lying) }
        #expect(signer.reasons.isEmpty && poster.submitted.isEmpty && poster.calls.isEmpty)
    }

    @Test("an id that is not the key's, or a key that is not a key, is refused")
    func malformed() async throws {
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-own", own))]}"#))
        let wrongID = try JSONDecoder().decode(DeviceRequest.self, from: Data(request("d-000000000000", newKey.pairingCode, newKey.publicKey).utf8))
        let badKey = try JSONDecoder().decode(DeviceRequest.self, from: Data(request(newKey.deviceId, newKey.pairingCode, "p256:AAAA").utf8))
        await #expect(throws: DeviceChangeSenderError.malformedRequest) { try await sender(poster).add(wrongID) }
        await #expect(throws: DeviceChangeSenderError.malformedRequest) { try await sender(poster).add(badKey) }
        #expect(signer.reasons.isEmpty)
    }

    @Test("a label the node would refuse is refused before Face ID")
    func invalidLabel() async throws {
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-own", own))]}"#))
        let long = try JSONDecoder().decode(DeviceRequest.self, from: Data(request(newKey.deviceId, newKey.pairingCode, newKey.publicKey, label: String(repeating: "a", count: 81)).utf8))
        await #expect(throws: DeviceChangeError.malformedLabel) { try await sender(poster).add(long) }
        #expect(signer.reasons.isEmpty && poster.submitted.isEmpty)
    }

    @Test("a refusal by the node is passed on")
    func refused() async throws {
        let poster = FakePoster(devices: devices(#"{"org":"acme","devices":[\#(device("d-own", own))]}"#))
        poster.result = .failure(NodeError.http(status: 409, message: "refused"))
        await #expect(throws: NodeError.http(status: 409, message: "refused")) { try await sender(poster).add(newKey) }
    }

    private func twoOrgs() -> DeviceList {
        devices(#"{"org":"acme","devices":[\#(device("d-a652124afda7", own, label: "iPhone"))]},{"org":"beta","devices":[\#(device("d-b00000000001", own, label: "iPhone"))]}"#)
    }

    @Test("a change the root's node holds is answered as held, and the next org is still asked")
    func held() async throws {
        let poster = FakePoster(devices: twoOrgs())
        poster.queue = [.success(DeviceChangeResult(outcome: .pending, message: "Approved here"))]
        let results = try await sender(poster).add(newKey)
        #expect(results.map(\.outcome) == [.pending, .applied])
        #expect(poster.submitted.count == 2)
    }

    @Test("a later org's failure keeps what the node answered for the orgs before it; the first org's failure is the failure itself")
    func partly() async throws {
        let poster = FakePoster(devices: twoOrgs())
        poster.queue = [.success(DeviceChangeResult(outcome: .pending, message: nil)), .failure(NodeError.http(status: 403, message: "no"))]
        do {
            _ = try await sender(poster).add(newKey)
            Issue.record("should fail")
        } catch let partly as DeviceChangePartlyAnswered {
            #expect(partly.answered.map(\.outcome) == [.pending])
            #expect(partly.cause as? NodeError == NodeError.http(status: 403, message: "no"))
        }
        let first = FakePoster(devices: twoOrgs())
        first.queue = [.failure(NodeError.http(status: 403, message: "no"))]
        await #expect(throws: NodeError.http(status: 403, message: "no")) { _ = try await sender(first).add(newKey) }
    }

    @Test("the messages are Japanese")
    func messages() {
        #expect(DeviceChangeSenderError.nowhereToAdd.errorDescription == Ja.Devices.nowhereToAdd)
        #expect(DeviceChangeSenderError.codeMismatch.errorDescription == Ja.Devices.codeMismatch)
        #expect(DeviceChangeSenderError.malformedRequest.errorDescription == Ja.Devices.malformedRequest)
    }
}

private final class FakeSource: DevicesSource, @unchecked Sendable {
    private let lock = NSLock()
    var result: Result<DeviceList, Error>
    var held: Result<[RootChangeRef], Error> = .success([])
    var capabilities: [String] = []
    /// Whether the node cannot say what it lists, and how many times it was asked.
    var aboutFails = false
    private var _aboutReads = 0
    var aboutReads: Int { lock.withLock { _aboutReads } }
    init(_ result: Result<DeviceList, Error>) { self.result = result }
    func about() async throws -> About {
        lock.withLock { _aboutReads += 1 }
        if aboutFails { throw NodeError.http(status: 502, message: nil) }
        return About(capabilities: capabilities)
    }

    /// Whether the next read waits, after it has taken its answer, until `releaseRead()`: an older read that ends after a newer one.
    private var holdsNext = false
    private var readGate: CheckedContinuation<Void, Never>?
    func holdNextRead() { lock.withLock { holdsNext = true } }
    var isHoldingRead: Bool { lock.withLock { readGate != nil } }
    func releaseRead() { lock.withLock { let waiting = readGate; readGate = nil; return waiting }?.resume() }

    func devices() async throws -> DeviceList {
        let (answer, holds): (Result<DeviceList, Error>, Bool) = lock.withLock {
            defer { holdsNext = false }
            return (result, holdsNext)
        }
        if holds { await withCheckedContinuation { continuation in lock.withLock { readGate = continuation } } }
        return try answer.get()
    }
    /// Whether the next read of the held changes waits, after it has taken its answer, until `releaseHeld()`.
    private var holdsNextHeld = false
    private var heldGate: CheckedContinuation<Void, Never>?
    func holdNextHeldRead() { lock.withLock { holdsNextHeld = true } }
    var isHoldingHeld: Bool { lock.withLock { heldGate != nil } }
    func releaseHeld() { lock.withLock { let waiting = heldGate; heldGate = nil; return waiting }?.resume() }

    func heldChanges() async throws -> [RootChangeRef] {
        let (answer, holds): (Result<[RootChangeRef], Error>, Bool) = lock.withLock {
            defer { holdsNextHeld = false }
            return (held, holdsNextHeld)
        }
        if holds { await withCheckedContinuation { continuation in lock.withLock { heldGate = continuation } } }
        return try answer.get()
    }
}

private final class FakeAdder: DeviceApprover, @unchecked Sendable {
    private let lock = NSLock()
    var result: Result<[DeviceChangeResult], Error> = .success([DeviceChangeResult(outcome: .applied, message: nil)])
    private var _added: [DeviceRequest] = []
    private var _shown: [DeviceFacts.AddPlan] = []
    /// The plans the store passed, one for each approval.
    var shown: [DeviceFacts.AddPlan] { lock.withLock { _shown } }
    var gate: CheckedContinuation<Void, Never>?
    var holds = false
    var added: [DeviceRequest] { lock.withLock { _added } }
    var isHolding: Bool { lock.withLock { gate != nil } }
    func release() { lock.withLock { let waiting = gate; gate = nil; return waiting }?.resume() }
    func approve(_ request: DeviceRequest, shown: DeviceFacts.AddPlan) async throws -> [DeviceChangeResult] {
        lock.withLock { _added.append(request); _shown.append(shown) }
        if lock.withLock({ holds }) { await withCheckedContinuation { c in lock.withLock { gate = c } } }
        return try lock.withLock { try result.get() }
    }
}

@MainActor
@Suite("DevicesStore")
struct DevicesStoreTests {
    private let own = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32)).publicKey
    private let newKey = Fixture.decode(DeviceRequest.self, "device-request")

    private func store(_ source: FakeSource, _ adder: FakeAdder) -> DevicesStore {
        DevicesStore(source: source, adder: adder, ownKey: own)
    }

    private var waiting: DeviceList {
        list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-own", own.string))]}],"requests":[\#(request(newKey.deviceId, newKey.pairingCode, newKey.publicKey)),\#(request("d-me", "x", own.string))]}"#)
    }

    @Test("a store told the key this app had before names the node's row of that key, and no other")
    func namesTheEarlierKey() async throws {
        let earlier = try SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0c, count: 32)).publicKey
        let both = list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-own", own.string)),\#(device("d-earlier", earlier.string))]}],"requests":[]}"#)
        let named = DevicesStore(source: FakeSource(.success(both)), adder: FakeAdder(), ownKey: own, earlierKey: earlier)
        await named.refresh()
        #expect(named.rows.filter(\.isEarlierKey).map(\.id) == ["d-earlier"])
        let plain = DevicesStore(source: FakeSource(.success(both)), adder: FakeAdder(), ownKey: own)
        await plain.refresh()
        #expect(plain.rows.allSatisfy { !$0.isEarlierKey })
    }

    /// The plan of the screen for the new key when `acme` lists this device and `beta` lists none of the account's: the one place a first device may be added.
    private func planOfFirstDevice(capabilities: [String], inHardware: Bool, aboutFails: Bool = false) async -> DeviceFacts.AddPlan? {
        let devices = list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-own", own.string))]},{"org":"beta","devices":[]}],"requests":[\#(request(newKey.deviceId, newKey.pairingCode, newKey.publicKey))]}"#)
        let source = FakeSource(.success(devices))
        source.capabilities = capabilities
        source.aboutFails = aboutFails
        let store = DevicesStore(source: source, adder: FakeAdder(), ownKey: own, isKeyInHardware: inHardware)
        await store.refresh()
        return store.plans[newKey.publicKey]
    }

    @Test("what the node lists is asked once for the screen, and again only while it could not say")
    func aboutIsReadOnce() async {
        let source = FakeSource(.success(waiting))
        let once = store(source, FakeAdder())
        await once.refresh()
        await once.refresh()
        #expect(source.aboutReads == 1)
        let unsaid = FakeSource(.success(waiting))
        unsaid.aboutFails = true
        let later = store(unsaid, FakeAdder())
        await later.refresh()
        await later.refresh()
        #expect(unsaid.aboutReads == 2, "a node that could not say is asked again with the next read")
        unsaid.aboutFails = false
        await later.refresh()
        await later.refresh()
        #expect(unsaid.aboutReads == 3, "and not again once it has said")
    }

    @Test("the first device of an org is offered only when the node lists it and this device's key is in hardware")
    func firstDeviceIsOffered() async throws {
        let offered = try #require(await planOfFirstDevice(capabilities: ["firstDeviceApproval"], inHardware: true))
        #expect(offered.addsFirst == ["beta"] && offered.waits.isEmpty)
        let notListed = try #require(await planOfFirstDevice(capabilities: [], inHardware: true))
        #expect(notListed.addsFirst.isEmpty && notListed.waits == ["beta"])
        let software = try #require(await planOfFirstDevice(capabilities: ["firstDeviceApproval"], inHardware: false))
        #expect(software.addsFirst.isEmpty && software.waits == ["beta"])
        let unsaid = try #require(await planOfFirstDevice(capabilities: ["firstDeviceApproval"], inHardware: true, aboutFails: true))
        #expect(unsaid.addsFirst.isEmpty && unsaid.waits == ["beta"], "a node that could not say is not taken for one that lists it")
    }

    private func held(_ kind: String, device: String?) -> RootChangeRef {
        RootChangeRef(id: "c1", org: "acme", what: "x", receivedAt: "2026-11-26T09:00:00Z", kind: kind, member: "alice", label: "iPhone", device: device)
    }

    private func refreshed(held changes: [RootChangeRef], adder: FakeAdder = FakeAdder(), approving: [DeviceChangeResult]? = nil) async -> DevicesStore {
        let source = FakeSource(.success(waiting))
        source.held = .success(changes)
        let store = DevicesStore(source: source, adder: adder, ownKey: own)
        await store.refresh()
        if let approving {
            adder.result = .success(approving)
            await store.confirm(newKey, shown: shown(store, newKey))
            await store.refresh()
        }
        return store
    }

    @Test("a request the node holds an add of for that device is held, in the app's words, and one it holds nothing for is not")
    func heldWordsComeFromTheNodeOnlyWhenItHoldsTheAdd() async {
        #expect(await refreshed(held: [held("addDevice", device: newKey.deviceId)]).held == [newKey.publicKey: RootChangeNotice.approvedHere])
        #expect(await refreshed(held: []).held.isEmpty)
    }

    @Test("a request this phone approved keeps the words it was told, and the node holding the add does not put the app's words over them")
    func wordsKnownForTheKeyAreKept() async {
        let said = DeviceChangeResult(outcome: .unknown("later"), message: "It will take a while.")
        let store = await refreshed(held: [held("addDevice", device: newKey.deviceId)], approving: [said])
        #expect(store.held == [newKey.publicKey: "It will take a while."])
    }

    @Test("only the add of that device is an add held at the node: another device's, another kind's, and a held change with no device are not")
    func onlyTheAddOfThatDeviceCounts() async {
        let others = [held("addDevice", device: "d-other"), held("removeDevice", device: newKey.deviceId), held("addMember", device: nil)]
        #expect(await refreshed(held: others).held.isEmpty)
        #expect(await refreshed(held: others + [held("addDevice", device: newKey.deviceId)]).held.keys.contains(newKey.publicKey))
    }

    @Test("the words of the orgs that held the add and of the node that was asleep are each said once")
    func heldWordsAreNotRepeated() async {
        let adder = FakeAdder()
        let results = [DeviceChangeResult(outcome: .pending, message: nil), DeviceChangeResult(outcome: .applied, message: nil), DeviceChangeResult(outcome: .pending, message: nil),
                       DeviceChangeResult(outcome: .queued, message: "asleep"), DeviceChangeResult(outcome: .queued, message: "asleep")]
        let store = await refreshed(held: [], adder: adder, approving: results)
        #expect(store.held[newKey.publicKey] == RootChangeNotice.approvedHere + "\n" + Ja.Devices.queued("asleep"))
        #expect(store.confirmed.isEmpty)
    }

    @Test("the open screen asks again every few seconds, so a new request needs no reload")
    func polls() {
        #expect(DevicesStore.pollSeconds == 4)
    }

    @Test("it reads the devices and the requests of others")
    func refresh() async {
        let store = store(FakeSource(.success(waiting)), FakeAdder())
        #expect(!store.isLoaded)
        await store.refresh()
        #expect(store.isLoaded)
        #expect(store.rows.map(\.id) == ["d-own"])
        #expect(store.rows[0].isThisPhone)
        #expect(store.requests.map(\.deviceId) == [newKey.deviceId])
    }

    @Test("a request already added in some orgs is still listed, with what approving does here and where it waits")
    func partlyApproved() async {
        let partly = list("""
        {"orgs":[{"org":"acme","devices":[\(device("d-own", own.string)),\(device(newKey.deviceId, newKey.publicKey))]},
        {"org":"beta","devices":[\(device("d-own-beta", own.string))]},{"org":"gamma","devices":[\(device("d-x", "other"))]}],
        "requests":[\(request(newKey.deviceId, newKey.pairingCode, newKey.publicKey))]}
        """)
        let store = store(FakeSource(.success(partly)), FakeAdder())
        await store.refresh()
        #expect(store.requests.map(\.deviceId) == [newKey.deviceId])
        let plan = store.plans[newKey.publicKey]
        #expect(plan?.adds == ["beta"])
        #expect(plan?.waits == ["gamma"])
    }

    @Test("a request this phone is in none of the lacking orgs for has a plan that cannot approve")
    func cannotApproveHere() async {
        let elsewhere = list("""
        {"orgs":[{"org":"acme","devices":[\(device("d-own", own.string)),\(device(newKey.deviceId, newKey.publicKey))]},
        {"org":"beta","devices":[\(device("d-x", "other"))]}],"requests":[\(request(newKey.deviceId, newKey.pairingCode, newKey.publicKey))]}
        """)
        let store = store(FakeSource(.success(elsewhere)), FakeAdder())
        await store.refresh()
        #expect(store.plans[newKey.publicKey]?.canApprove == false)
        #expect(store.plans[newKey.publicKey]?.waits == ["beta"])
    }

    @Test("a failed read says why and keeps what was shown")
    func failure() async {
        let source = FakeSource(.success(waiting))
        let store = store(source, FakeAdder())
        await store.refresh()
        source.result = .failure(NodeError.http(status: 502, message: nil))
        await store.refresh()
        #expect(store.loadFailure == "HTTP 502")
        #expect(store.rows.count == 1)
        source.result = .success(waiting)
        await store.refresh()
        #expect(store.loadFailure == nil)
    }

    @Test("a list that was never read and could not be read is unreadable; one that was read once is not, whatever the next read says")
    func unreadable() async {
        let source = FakeSource(.failure(NodeError.http(status: 502, message: nil)))
        let store = store(source, FakeAdder())
        #expect(!store.isUnreadable, "before the first answer nothing is said")
        await store.refresh()
        #expect(store.isUnreadable)
        source.result = .success(waiting)
        await store.refresh()
        #expect(!store.isUnreadable)
        source.result = .failure(NodeError.http(status: 502, message: nil))
        await store.refresh()
        #expect(!store.isUnreadable, "the count that was read stays")
    }

    private func listing(_ extra: [String] = [], requests: [String] = []) -> DeviceList {
        list(#"{"orgs":[{"org":"acme","devices":[\#(([device("d-own", own.string)] + extra).joined(separator: ","))]}],"requests":[\#(requests.joined(separator: ","))]}"#)
    }

    /// Starts a read that takes `stale` and waits, then lets a newer read take `fresh` and end, then lets the older one end.
    private func overlap(_ source: FakeSource, _ store: DevicesStore, stale: Result<DeviceList, Error>, fresh: Result<DeviceList, Error>) async {
        source.result = stale
        source.holdNextRead()
        let older = Task { await store.refresh() }
        while !source.isHoldingRead { await Task.yield() }
        source.result = fresh
        await store.refresh()
        source.releaseRead()
        await older.value
    }

    @Test("an older read that ends after a newer one does not bring back a device the newer read no longer lists")
    func olderReadDoesNotBringBackARemovedDevice() async {
        let source = FakeSource(.success(listing()))
        let store = store(source, FakeAdder())
        await overlap(source, store, stale: .success(listing([device("d-gone", newKey.publicKey)])), fresh: .success(listing()))
        #expect(store.rows.map(\.id) == ["d-own"], "the device was removed before the newer read, and the older read saw it")
    }

    @Test("an older read that ends after a newer one does not take back what this phone confirmed for a request the newer read lists")
    func olderReadKeepsTheLocalConfirmation() async {
        let withRequest = listing(requests: [request(newKey.deviceId, newKey.pairingCode, newKey.publicKey)])
        let source = FakeSource(.success(withRequest))
        let store = store(source, FakeAdder())
        await store.refresh()
        await store.confirm(newKey, shown: shown(store, newKey))
        #expect(store.confirmed[newKey.publicKey] != nil)
        await overlap(source, store, stale: .success(listing()), fresh: .success(withRequest))
        #expect(store.confirmed[newKey.publicKey] != nil, "the older list did not have the request yet, and filtered the confirmation away for good")
        #expect(store.requests.map(\.publicKey) == [newKey.publicKey])
    }

    private func additionHeldAtTheNode() -> RootChangeRef {
        RootChangeRef(id: "c1", org: "acme", what: "x", receivedAt: "2026-11-26T09:00:00Z", kind: "addDevice", member: "alice", label: "iPhone", device: newKey.deviceId)
    }

    @Test("an older read that is still asking what the node holds when a newer one ends does not put its older answer over the newer")
    func olderHeldReadDoesNotOverwrite() async {
        let withRequest = listing(requests: [request(newKey.deviceId, newKey.pairingCode, newKey.publicKey)])
        let source = FakeSource(.success(withRequest))
        source.held = .success([additionHeldAtTheNode()])
        source.holdNextHeldRead()
        let store = store(source, FakeAdder())
        let older = Task { await store.refresh() }
        while !source.isHoldingHeld { await Task.yield() }
        source.held = .success([])
        await store.refresh()
        #expect(store.held.isEmpty, "the node no longer holds the addition")
        source.releaseHeld()
        await older.value
        #expect(store.held.isEmpty, "the older read asked before the node let go of it")
    }

    @Test("an older read that fails after a newer one answered shows no failure, and the answer stays")
    func olderFailureDoesNotCoverANewerAnswer() async {
        let source = FakeSource(.success(listing()))
        let store = store(source, FakeAdder())
        await overlap(source, store, stale: .failure(NodeError.http(status: 502, message: nil)), fresh: .success(listing()))
        #expect(store.loadFailure == nil)
        #expect(store.isLoaded && store.rows.count == 1)
    }

    @Test("a read that was cancelled (the reload replaced it) says nothing and keeps what was shown", arguments: [CancellationError() as any Error, URLError(.cancelled) as any Error])
    func cancelledRead(error: any Error) async {
        let source = FakeSource(.success(waiting))
        let store = store(source, FakeAdder())
        await store.refresh()
        source.result = .failure(error)
        await store.refresh()
        #expect(store.loadFailure == nil, "a cancellation says nothing about the node")
        #expect(store.rows.count == 1)
        #expect(store.isLoaded)
    }

    @Test("confirming passes the plan the screen showed for the request, so that the approval adds the key to those orgs only")
    func confirmPassesTheShownPlan() async throws {
        let source = FakeSource(.success(waiting))
        let adder = FakeAdder()
        let store = store(source, adder)
        await store.refresh()
        let asked = store.requests[0]
        let shown = try #require(store.plans[asked.publicKey])
        // The list moves on after the card was drawn; what is passed is still what the card showed.
        source.result = .success(list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-own", own.string))]},{"org":"beta","devices":[\#(device("d-own", own.string))]}],"requests":[\#(request(newKey.deviceId, newKey.pairingCode, newKey.publicKey))]}"#))
        await store.refresh()
        #expect(store.plans[asked.publicKey] != shown, "the list as read now has another plan for the request")
        await store.confirm(asked, shown: shown)
        #expect(adder.shown == [shown])
    }

    @Test("an approval that signed nothing because the orgs changed says so, and the list is read again so that the screen shows the new plan")
    func planChangedReadsAgain() async throws {
        let source = FakeSource(.success(waiting))
        let adder = FakeAdder()
        adder.result = .failure(DeviceChangeSenderError.planChanged)
        let store = store(source, adder)
        await store.refresh()
        let asked = store.requests[0]
        #expect(store.plans[asked.publicKey]?.adds == ["acme"])
        source.result = .success(list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-own", own.string))]},{"org":"beta","devices":[\#(device("d-own", own.string))]}],"requests":[\#(request(newKey.deviceId, newKey.pairingCode, newKey.publicKey))]}"#))
        await store.confirm(asked, shown: shown(store, asked))
        #expect(store.confirmFailures[asked.publicKey] == Ja.Devices.planChanged)
        #expect(store.plans[asked.publicKey]?.adds == ["acme", "beta"], "the screen reads the list again and shows the orgs an approval would add the key to now")
        #expect(store.confirmed.isEmpty && store.held.isEmpty)
    }

    @Test("confirming adds the device, says so, and the list is read again")
    func confirm() async {
        let source = FakeSource(.success(waiting))
        let adder = FakeAdder()
        let store = store(source, adder)
        await store.refresh()
        let request = store.requests[0]
        source.result = .success(list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-own", own.string)),\#(device(newKey.deviceId, newKey.publicKey))]}],"requests":[]}"#))
        await store.confirm(request, shown: shown(store, request))
        #expect(adder.added == [request])
        #expect(store.rows.count == 2)
        #expect(store.requests.isEmpty)
        #expect(store.confirmed.isEmpty, "a confirmed message is dropped when the request leaves the list")
        #expect(store.confirming.isEmpty)
    }

    @Test("a queued change says the org's node is asleep")
    func queued() async {
        let adder = FakeAdder()
        adder.result = .success([DeviceChangeResult(outcome: .queued, message: "node asleep")])
        let store = store(FakeSource(.success(waiting)), adder)
        await store.refresh()
        await store.confirm(store.requests[0], shown: shown(store, store.requests[0]))
        #expect(store.confirmed[newKey.publicKey] == Ja.Devices.queued("node asleep"))
    }

    @Test("an add whose signature was not made: a cancel says nothing, a lock says what to do, any other says the app's words; once an earlier org answered, only what is known")
    func addSigningFails() async {
        let cases: [(any Error, hasAnswered: Bool, String?)] = [
            (SigningFailure.cancelled, false, nil),
            (SigningFailure.biometryLocked(.faceID, .iPad), false, "Face ID が使えなくなっています。iPad のパスコードを入力して使えるようにしてから、もう一度試してください。"),
            (SigningFailure.other, false, Ja.Failure.couldNotSign),
            (DeviceChangePartlyAnswered(answered: [DeviceChangeResult(outcome: .queued, message: "node asleep")], cause: SigningFailure.cancelled), true, nil),
            (DeviceChangePartlyAnswered(answered: [DeviceChangeResult(outcome: .queued, message: "node asleep")], cause: SigningFailure.other), true, "署名できなかった組織があります。先に答えた組織の結果は、そのまま残してあります。もう一度試してください。"),
        ]
        for (error, hasAnswered, said) in cases {
            let adder = FakeAdder()
            adder.result = .failure(error)
            let store = store(FakeSource(.success(waiting)), adder)
            await store.refresh()
            await store.confirm(store.requests[0], shown: shown(store, store.requests[0]))
            #expect(store.confirmFailures[newKey.publicKey] == said, "\(error)")
            #expect(store.confirming.isEmpty)
            #expect((store.confirmed[newKey.publicKey] != nil) == hasAnswered, "the answer of an org that answered first stays, and only then (\(error))")
            #expect(said != "理由は分かりません", "never the bare fragment")
        }
        #expect(!Ja.Failure.couldNotSign.contains("Face ID"), "the words name no biometry")
        #expect(!Ja.Failure.couldNotSignSome.contains("送"), "a change is tried again, not sent")
    }


    @Test("a failed add says why and can be tried again")
    func addFails() async {
        let adder = FakeAdder()
        adder.result = .failure(DeviceChangeSenderError.codeMismatch)
        let store = store(FakeSource(.success(waiting)), adder)
        await store.refresh()
        await store.confirm(store.requests[0], shown: shown(store, store.requests[0]))
        #expect(store.confirmFailures[newKey.publicKey] == Ja.Devices.codeMismatch)
        adder.result = .success([DeviceChangeResult(outcome: .applied, message: nil)])
        await store.confirm(store.requests[0], shown: shown(store, store.requests[0]))
        #expect(store.confirmFailures[newKey.publicKey] == nil)
        #expect(adder.added.count == 2)
    }

    @Test("while a request is being confirmed, confirming it again adds nothing more")
    func noDouble() async {
        let adder = FakeAdder()
        adder.holds = true
        let store = store(FakeSource(.success(waiting)), adder)
        await store.refresh()
        let request = store.requests[0]
        let first = Task { await store.confirm(request, shown: shown(store, request)) }
        await waitUntil { adder.isHolding }
        #expect(store.confirming == [request.publicKey])
        await store.confirm(request, shown: shown(store, request))
        adder.release()
        await first.value
        #expect(adder.added.count == 1)
    }
}

@MainActor
@Suite("DevicesStore: a change the root's node holds")
struct DevicesHeldTests {
    private let own = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32)).publicKey
    private let newKey = Fixture.decode(DeviceRequest.self, "device-request")

    private var waiting: DeviceList {
        list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-own", own.string))]}],"requests":[\#(request(newKey.deviceId, newKey.pairingCode, newKey.publicKey))]}"#)
    }

    private func confirmed(_ results: Result<[DeviceChangeResult], Error>) async -> DevicesStore {
        let adder = FakeAdder()
        adder.result = results
        let store = DevicesStore(source: FakeSource(.success(waiting)), adder: adder, ownKey: own)
        await store.refresh()
        await store.confirm(store.requests[0], shown: shown(store, store.requests[0]))
        return store
    }

    private func result(_ outcome: DeviceChangeResult.Outcome, _ message: String? = nil) -> DeviceChangeResult { DeviceChangeResult(outcome: outcome, message: message) }

    @Test("a pending approval is said in the app's words, with the node's message ignored, and is not said as an add")
    func pending() async {
        let store = await confirmed(.success([result(.pending, "Approved here; it takes effect once the root key's node signs it")]))
        #expect(store.held[newKey.publicKey] == "ここでは承認しました。組織の鍵のノードが署名すると有効になります。そのノードで agency root-sign を実行してください。")
        #expect(store.confirmed.isEmpty && store.confirmFailures.isEmpty)
    }

    @Test("an outcome the app does not know is never a success: said with the node's message, or without one that it is not known and where the result is")
    func unknown() async {
        let said = await confirmed(.success([result(.unknown("later"), "It will take a while.")]))
        #expect(said.held[newKey.publicKey] == "It will take a while." && said.confirmed.isEmpty)
        let silent = await confirmed(.success([result(.unknown("later"))]))
        #expect(silent.held[newKey.publicKey] == Ja.Devices.unknownOutcome && silent.confirmed.isEmpty)
        let empty = await confirmed(.success([result(.unknown("later"), "")]))
        #expect(empty.held[newKey.publicKey] == Ja.Devices.unknownOutcome && empty.confirmed.isEmpty)
    }

    @Test("with several orgs, a held one is not turned into a success by the others, and a node that was asleep is still said")
    func several() async {
        let store = await confirmed(.success([result(.pending), result(.applied), result(.pending), result(.queued, "asleep")]))
        #expect(store.held[newKey.publicKey] == RootChangeNotice.approvedHere + "\n" + Ja.Devices.queued("asleep"))
        #expect(store.confirmed.isEmpty)
    }

    @Test("an add that was answered stays an add, as before")
    func applied() async {
        let store = await confirmed(.success([result(.applied), result(.delivered)]))
        #expect(store.held.isEmpty && store.confirmed[newKey.publicKey] == Ja.Devices.confirmed("iPhone"))
    }

    @Test("a later org's failure keeps what an earlier one held, and says why")
    func partly() async {
        let store = await confirmed(.failure(DeviceChangePartlyAnswered(answered: [result(.pending)], cause: NodeError.http(status: 403, message: "no"))))
        #expect(store.held[newKey.publicKey] == RootChangeNotice.approvedHere)
        #expect(store.confirmFailures[newKey.publicKey] == "no")
    }

    private func held(_ kind: String, device: String?) -> RootChangeRef {
        RootChangeRef(id: "c1", org: "acme", what: "x", receivedAt: "2026-11-26T09:00:00Z", kind: kind, member: "alice", label: "iPhone", device: device)
    }

    @Test("a request approved before, which the node still holds, is held when the screen is opened again, and cannot be approved again")
    func heldAtTheNode() async {
        let source = FakeSource(.success(waiting))
        source.held = .success([held("addDevice", device: newKey.deviceId)])
        let store = DevicesStore(source: source, adder: FakeAdder(), ownKey: own)
        await store.refresh()
        #expect(store.held[newKey.publicKey] == RootChangeNotice.approvedHere)
        #expect(store.heldHere.isEmpty)
    }

    @Test("only the add of that device holds it: another device's, another kind's, and a held change with no device do not")
    func heldAtTheNodeIsThatDevice() async {
        let source = FakeSource(.success(waiting))
        source.held = .success([held("addDevice", device: "d-other"), held("removeDevice", device: newKey.deviceId), held("addMember", device: nil)])
        let store = DevicesStore(source: source, adder: FakeAdder(), ownKey: own)
        await store.refresh()
        #expect(store.held.isEmpty)
    }

    @Test("what the node held is not held any more once it says so, and a read of it that fails leaves what was known")
    func heldAtTheNodeGoes() async {
        let source = FakeSource(.success(waiting))
        source.held = .success([held("addDevice", device: newKey.deviceId)])
        let store = DevicesStore(source: source, adder: FakeAdder(), ownKey: own)
        await store.refresh()
        source.held = .failure(NodeError.http(status: 502, message: nil))
        await store.refresh()
        #expect(store.held[newKey.publicKey] != nil && store.loadFailure == nil)
        source.held = .success([])
        await store.refresh()
        #expect(store.held.isEmpty)
    }

    @Test("what is held goes when the request leaves the list")
    func leaves() async {
        let source = FakeSource(.success(waiting))
        let adder = FakeAdder()
        adder.result = .success([result(.pending)])
        let store = DevicesStore(source: source, adder: adder, ownKey: own)
        await store.refresh()
        await store.confirm(store.requests[0], shown: shown(store, store.requests[0]))
        #expect(!store.held.isEmpty)
        source.result = .success(list(#"{"orgs":[{"org":"acme","devices":[\#(device("d-own", own.string)),\#(device(newKey.deviceId, newKey.publicKey))]}],"requests":[]}"#))
        await store.refresh()
        #expect(store.held.isEmpty)
    }
}
