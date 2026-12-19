@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

private final class FakeClient: PairingClient, @unchecked Sendable {
    private let lock = NSLock()
    var list: Result<DeviceList, Error>
    /// What the next reads answer, one each, before `list` is answered again.
    var script: [Result<DeviceList, Error>] = []
    var requestAnswer: Result<DeviceRequest, Error>
    private var _requests: [(label: String, key: String)] = []
    private var _custodies: [Custody?] = []
    private var _lists = 0
    var about: Result<About, Error> = .success(About(capabilities: []))
    var gate: CheckedContinuation<Void, Never>?
    var holdsRequest = false

    init(list: Result<DeviceList, Error>, request: Result<DeviceRequest, Error> = .success(Fixture.decode(DeviceRequest.self, "device-request"))) {
        self.list = list
        requestAnswer = request
    }

    var requests: [(label: String, key: String)] { lock.withLock { _requests } }
    /// What each request said of the key's custody, in order.
    var custodies: [Custody?] { lock.withLock { _custodies } }
    var lists: Int { lock.withLock { _lists } }

    /// Whether the first read waits, after it has taken its answer, until `releaseRead()`: an older read that ends after a newer one.
    var holdsFirstRead = false
    private var readGate: CheckedContinuation<Void, Never>?
    var isHoldingRead: Bool { lock.withLock { readGate != nil } }
    func releaseRead() { lock.withLock { let waiting = readGate; readGate = nil; return waiting }?.resume() }

    func devices() async throws -> DeviceList {
        let (answer, holds): (Result<DeviceList, Error>, Bool) = lock.withLock {
            _lists += 1
            return (script.isEmpty ? list : script.removeFirst(), holdsFirstRead && _lists == 1)
        }
        if holds { await withCheckedContinuation { continuation in lock.withLock { readGate = continuation } } }
        return try answer.get()
    }
    func about() async throws -> About { try about.get() }
    func requestDevice(label: String, publicKey: String, custody: Custody?) async throws -> DeviceRequest {
        lock.withLock { _requests.append((label, publicKey)); _custodies.append(custody) }
        if lock.withLock({ holdsRequest }) {
            await withCheckedContinuation { continuation in lock.withLock { gate = continuation } }
        }
        return try requestAnswer.get()
    }
    var isHolding: Bool { lock.withLock { gate != nil } }
    func release() { lock.withLock { let waiting = gate; gate = nil; return waiting }?.resume() }
}

@MainActor
@Suite("PairingStore")
struct PairingStoreTests {
    private let key = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0b, count: 32)).publicKey

    private func list(devices: [(org: String, key: String)] = [], requests: [String] = []) -> Result<DeviceList, Error> {
        let orgs = Dictionary(grouping: devices, by: \.org).map { org, items in
            #"{"org":"\#(org)","devices":[\#(items.map { #"{"addedAt":"2026-11-24T12:00:00Z","id":"d-x","label":"x","publicKey":"\#($0.key)"}"# }.joined(separator: ","))]}"#
        }
        let reqs = requests.map { #"{"deviceId":"d-r","label":"iPhone","pairingCode":"a652-124a-fda7","publicKey":"\#($0)","requestedAt":"2026-11-24T12:00:00Z"}"# }
        let json = #"{"orgs":[\#(orgs.joined(separator: ","))],"requests":[\#(reqs.joined(separator: ","))]}"#
        return .success(try! JSONDecoder().decode(DeviceList.self, from: Data(json.utf8)))
    }

    private func store(_ client: FakeClient) -> PairingStore {
        PairingStore(client: client, key: key, label: "iPhone", custody: .claiming(.hardware, of: key), pause: {})
    }

    private func added(in org: String = "acme") -> Result<DeviceList, Error> { list(devices: [(org, key.string)]) }

    @Test("a node that lists deviceCustody is told this key is kept in hardware, and one that does not is asked as before")
    func statesCustody() async {
        let listing = FakeClient(list: list())
        listing.about = .success(About(capabilities: ["pushDevice", "deviceCustody"]))
        await store(listing).requestAdd()
        #expect(listing.custodies == [.hardware])
        let older = FakeClient(list: list())
        older.about = .success(About(capabilities: ["pushDevice"]))
        await store(older).requestAdd()
        #expect(older.custodies == [nil], "an older node refuses a field it does not know: none is said")
        let without = FakeClient(list: list())
        without.about = .failure(NodeError.http(status: 404, message: nil))
        await store(without).requestAdd()
        #expect(without.custodies == [nil], "a node with no about route lists nothing")
    }

    @Test("only a claim of the key that asks is said: one made from another key than this phone's says nothing, one of no key in particular (a file's) is this phone's")
    func claimOfAnotherKey() async {
        let other = try! SoftwareP256Signer(rawPrivateKey: Data(repeating: 0x0c, count: 32)).publicKey
        let cases: [(DeviceKeyCustody, [Custody?])] = [
            (.claiming(.hardware, of: key), [.hardware]),
            (.claiming(.hardware, of: other), [nil]),
            (.file, [.file]),
        ]
        for (claim, said) in cases {
            let client = FakeClient(list: list())
            client.about = .success(About(capabilities: ["deviceCustody"]))
            await PairingStore(client: client, key: key, label: "iPhone", custody: claim).requestAdd()
            #expect(client.custodies == said, "\(claim.word)")
        }
    }

    @Test("a node that cannot say what it lists now is not asked to add the phone, so the custody is never left out by chance")
    func aboutFails() async {
        let client = FakeClient(list: list())
        client.about = .failure(NodeError.http(status: 503, message: "busy"))
        let store = store(client)
        await store.requestAdd()
        #expect(client.requests.isEmpty, "no request was made")
        #expect(store.status == .failed("busy"))
        client.about = .success(About(capabilities: ["deviceCustody"]))
        await store.requestAdd()
        #expect(client.custodies == [.hardware], "asked again, it says hardware")
    }

    @Test("the code shown is this key's, computed as the node does")
    func code() {
        #expect(store(FakeClient(list: list())).pairingCode == "a652-124a-fda7")
    }

    @Test("a key that is a device in an org is ready, with the orgs it is added to")
    func ready() async {
        let client = FakeClient(list: list(devices: [("acme", key.string), ("beta", key.string), ("gamma", "someone-else")]))
        let store = store(client)
        #expect(store.status == .checking)
        await store.refresh()
        #expect(store.isReady)
        if case .ready(let orgs) = store.status { #expect(Set(orgs) == ["acme", "beta"]) } else { Issue.record("should be ready") }
    }

    @Test("a phone that was waiting and is found added has just been added, once; one found added when the app opens has not")
    func justAdded() async {
        let client = FakeClient(list: list(devices: [("acme", "other")], requests: [key.string]))
        let store = store(client)
        await store.refresh()
        #expect(!store.isJustAdded, "waiting is not added")
        client.list = added()
        await store.refresh()
        #expect(store.isReady && store.isJustAdded)
        store.noteAddedSeen()
        #expect(!store.isJustAdded)
        await store.refresh()
        #expect(!store.isJustAdded, "it is said once")
        let opened = self.store(FakeClient(list: added()))
        await opened.refresh()
        #expect(opened.isReady && !opened.isJustAdded, "a phone found added was not waiting")
    }

    @Test("a request with this key waits, and shows the node's code")
    func waiting() async {
        let client = FakeClient(list: list(devices: [("acme", "other")], requests: ["p256:other", key.string]))
        let store = store(client)
        await store.refresh()
        #expect(store.status == .waiting(code: "a652-124a-fda7", approval: .fromDevices(labels: ["x"])))
        #expect(!store.isReady)
    }

    private func listWithDevices(_ devices: [(org: String, id: String, label: String, at: String)], requests: [String] = []) -> Result<DeviceList, Error> {
        let orgs = Dictionary(grouping: devices, by: \.org).map { org, items in
            #"{"org":"\#(org)","devices":[\#(items.map { #"{"addedAt":"\#($0.at)","id":"\#($0.id)","label":"\#($0.label)","publicKey":"k-\#($0.id)"}"# }.joined(separator: ","))]}"#
        }
        let reqs = requests.map { #"{"deviceId":"d-r","label":"iPhone","pairingCode":"a652-124a-fda7","publicKey":"\#($0)","requestedAt":"2026-11-24T12:00:00Z"}"# }
        return .success(try! JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[\#(orgs.joined(separator: ","))],"requests":[\#(reqs.joined(separator: ","))]}"#.utf8)))
    }

    @Test("with devices already, approval is from them, named by their labels, oldest first, each once")
    func approvalFromDevices() async {
        let client = FakeClient(list: listWithDevices([
            ("acme", "d-2", "iPad", "2026-11-25T12:00:00Z"), ("acme", "d-1", "MacBook", "2026-11-24T12:00:00Z"),
            ("beta", "d-1", "MacBook", "2026-11-24T12:00:00Z"),
        ], requests: [key.string]))
        let store = store(client)
        await store.refresh()
        #expect(store.status == .waiting(code: "a652-124a-fda7", approval: .fromDevices(labels: ["MacBook", "iPad"])))
    }

    /// The account's orgs, each with the devices it holds: `("acme", "d-1", "MacBook", key)`; an org with no device is `("beta", nil, ...)`.
    private func listOfOrgs(_ orgs: [(org: String, devices: [(id: String, label: String, key: String)])], requests: [String] = []) -> Result<DeviceList, Error> {
        let body = orgs.map { entry in
            #"{"org":"\#(entry.org)","devices":[\#(entry.devices.map { #"{"addedAt":"2026-11-24T12:00:00Z","id":"\#($0.id)","label":"\#($0.label)","publicKey":"\#($0.key)"}"# }.joined(separator: ","))]}"#
        }
        let reqs = requests.map { #"{"deviceId":"d-r","label":"iPhone","pairingCode":"a652-124a-fda7","publicKey":"\#($0)","requestedAt":"2026-11-24T12:00:00Z"}"# }
        return .success(try! JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[\#(body.joined(separator: ","))],"requests":[\#(reqs.joined(separator: ","))]}"#.utf8)))
    }

    @Test("a key that is a device of some orgs and not of others is ready, and names the orgs that lack it")
    func lackingOrgs() async {
        let client = FakeClient(list: listOfOrgs([
            ("acme", [("d-me", "iPhone", key.string), ("d-mac", "MacBook", "k-mac")]), ("beta", [("d-mac-b", "MacBook", "k-mac")]), ("gamma", []),
        ]))
        let store = store(client)
        await store.refresh()
        #expect(store.status == .ready(orgs: ["acme"]))
        #expect(store.lacking?.orgs == ["beta", "gamma"])
        #expect(store.lacking?.isAsked == false)
        #expect(store.lacking?.approval == .fromDevices(labels: ["MacBook"]), "approval is from the devices of the lacking orgs")
    }

    @Test("a key that is in every org lacks nothing, and one that is in none has no lacking orgs to name")
    func nothingLacking() async {
        let everywhere = store(FakeClient(list: listOfOrgs([("acme", [("d-me", "iPhone", key.string)]), ("beta", [("d-me", "iPhone", key.string)])])))
        await everywhere.refresh()
        #expect(everywhere.status == .ready(orgs: ["acme", "beta"]) && everywhere.lacking == nil)
        let none = store(FakeClient(list: listOfOrgs([("acme", [("d-x", "Mac", "k-x")])])))
        await none.refresh()
        #expect(none.status == .notRequested && none.lacking == nil)
    }

    @Test("asking for the missing orgs keeps the key ready and marks the request as asked; a lacking org with no device is approved at the node")
    func asksForTheMissing() async {
        let ready = listOfOrgs([("acme", [("d-me", "iPhone", key.string)]), ("beta", [])])
        let asked = listOfOrgs([("acme", [("d-me", "iPhone", key.string)]), ("beta", [])], requests: [key.string])
        let client = FakeClient(list: ready)
        let store = store(client)
        await store.refresh()
        client.list = asked
        await store.requestAdd()
        #expect(client.requests.map(\.key) == [key.string])
        #expect(store.status == .ready(orgs: ["acme"]), "a phone that is a device somewhere stays one while it asks")
        #expect(store.lacking == PairingStore.Lacking(orgs: ["beta"], isAsked: true, approval: .atTheNode(command: PairingStore.defaultCommand)))
    }

    @Test("with no device in any org, approval is at the node's machine with the command")
    func approvalAtNode() async {
        let client = FakeClient(list: list(devices: [("acme", key.string)].filter { _ in false }, requests: [key.string]))
        let store = store(client)
        await store.refresh()
        #expect(store.status == .waiting(code: "a652-124a-fda7", approval: .atTheNode(command: PairingStore.defaultCommand)))
        #expect(PairingStore.defaultCommand == "agency device-add")
    }

    private func listWithNode(command: String?, requests: [String]) -> Result<DeviceList, Error> {
        let node = command.map { #","node":{"url":"https://agency.example","dataDir":"/srv/agency","command":\#(String(decoding: try! JSONEncoder().encode($0), as: UTF8.self))}"# } ?? ""
        let reqs = requests.map { #"{"deviceId":"d-r","label":"iPhone","pairingCode":"a652-124a-fda7","publicKey":"\#($0)","requestedAt":"2026-11-24T12:00:00Z"}"# }
        return .success(try! JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[],"requests":[\#(reqs.joined(separator: ","))]\#(node)}"#.utf8)))
    }

    @Test("the node's own command is shown when it gave one, and the default when it did not")
    func nodeCommand() async {
        let given = store(FakeClient(list: listWithNode(command: "/opt/agency/bin/agency --dir /srv/agency device-add", requests: [key.string])))
        await given.refresh()
        #expect(given.status == .waiting(code: "a652-124a-fda7", approval: .atTheNode(command: "/opt/agency/bin/agency --dir /srv/agency device-add")))
        let absent = store(FakeClient(list: listWithNode(command: nil, requests: [key.string])))
        await absent.refresh()
        #expect(absent.status == .waiting(code: "a652-124a-fda7", approval: .atTheNode(command: "agency device-add")))
    }

    @Test("a command that is empty, too long, or holds a control character is ignored", arguments: [
        "", "   ", String(repeating: "a", count: 501), "agency device-add\u{07}", "agency\ndevice-add", "agency\u{1B}[2Jdevice-add",
    ])
    func badCommand(command: String) async {
        let store = store(FakeClient(list: listWithNode(command: command, requests: [key.string])))
        await store.refresh()
        #expect(store.status == .waiting(code: "a652-124a-fda7", approval: .atTheNode(command: "agency device-add")))
    }

    @Test("a command of exactly 500 characters is shown")
    func longestCommand() async {
        let command = String(repeating: "a", count: 500)
        let store = store(FakeClient(list: listWithNode(command: command, requests: [key.string])))
        await store.refresh()
        #expect(store.status == .waiting(code: "a652-124a-fda7", approval: .atTheNode(command: command)))
    }

    @Test("when the account has devices the node's command is not needed")
    func devicesBeatCommand() async {
        let json = #"{"orgs":[{"org":"acme","devices":[{"addedAt":"2026-11-24T12:00:00Z","id":"d-1","label":"MacBook","publicKey":"k1"}]}],"requests":[{"deviceId":"d-r","label":"iPhone","pairingCode":"a652-124a-fda7","publicKey":"\#(key.string)","requestedAt":"2026-11-24T12:00:00Z"}],"node":{"command":"agency device-add"}}"#
        let store = store(FakeClient(list: .success(try! JSONDecoder().decode(DeviceList.self, from: Data(json.utf8)))))
        await store.refresh()
        #expect(store.status == .waiting(code: "a652-124a-fda7", approval: .fromDevices(labels: ["MacBook"])))
    }

    @Test("asking when the account has devices says to approve from them")
    func askingWithDevices() async {
        let client = FakeClient(list: listWithDevices([("acme", "d-1", "MacBook", "2026-11-24T12:00:00Z")]))
        let store = store(client)
        await store.requestAdd()
        #expect(store.status == .waiting(code: "506e-f187-9d74", approval: .fromDevices(labels: ["MacBook"])))
    }

    @Test("when the list cannot be read right after asking, the node's machine is the way that always works")
    func askingWithoutTheList() async {
        let client = FakeClient(list: .failure(NodeError.http(status: 503, message: nil)))
        let store = store(client)
        await store.requestAdd()
        #expect(store.status == .waiting(code: "506e-f187-9d74", approval: .atTheNode(command: PairingStore.defaultCommand)))
    }

    @Test("a key nobody has seen is not requested yet")
    func notRequested() async {
        let store = store(FakeClient(list: list(devices: [("acme", "other")], requests: ["p256:other"])))
        await store.refresh()
        #expect(store.status == .notRequested)
    }

    @Test("a device of another key in the org does not make this one ready")
    func otherKey() async {
        let store = store(FakeClient(list: list(devices: [("acme", "someone-else")])))
        await store.refresh()
        #expect(!store.isReady)
    }

    @Test("a read that fails after the node said the phone is added leaves it added, and says nothing of not being added")
    func failedReadKeepsTheLastAnswer() async {
        let client = FakeClient(list: added())
        let store = store(client)
        await store.refresh()
        #expect(store.status == .ready(orgs: ["acme"]))
        client.list = .failure(NodeError.http(status: 502, message: nil))
        await store.refresh()
        #expect(store.status == .ready(orgs: ["acme"]))
        #expect(store.hasAnswer && store.isReady)
    }

    @Test("an older read that ends after a newer one does not put its answer over the newer: the phone that was added stays added")
    func olderReadEndingLateIsDropped() async {
        let client = FakeClient(list: added())
        client.script = [list(), added()]
        client.holdsFirstRead = true
        let store = store(client)
        let older = Task { await store.refresh() }
        while !client.isHoldingRead { await Task.yield() }
        await store.refresh()
        #expect(store.status == .ready(orgs: ["acme"]))
        client.releaseRead()
        await older.value
        #expect(store.status == .ready(orgs: ["acme"]), "the older read saw the phone before it was added")
    }

    @Test("an older read that ends in a refusal, after a newer one answered, does not put its failure over the newer answer")
    func olderRefusalEndingLateIsDropped() async {
        let client = FakeClient(list: added())
        client.script = [.failure(NodeError.http(status: 403, message: "this device is revoked")), added()]
        client.holdsFirstRead = true
        let store = store(client)
        let older = Task { await store.refresh() }
        while !client.isHoldingRead { await Task.yield() }
        await store.refresh()
        #expect(store.status == .ready(orgs: ["acme"]))
        client.releaseRead()
        await older.value
        #expect(store.status == .ready(orgs: ["acme"]), "the older read was refused before the newer one answered")
    }

    @Test("a read that was cancelled by the reload changes nothing and is not asked again, before any answer and after one", arguments: [CancellationError() as any Error, URLError(.cancelled) as any Error])
    func cancelledReadChangesNothing(error: any Error) async {
        let first = FakeClient(list: .failure(error))
        let before = store(first)
        await before.refresh()
        #expect(before.status == .checking, "no answer, no failure: the newest read is the one that says")
        #expect(first.lists == 1, "a cancelled read is not tried again")

        let answered = FakeClient(list: added())
        let after = store(answered)
        await after.refresh()
        answered.list = .failure(error)
        let reads = answered.lists
        await after.refresh()
        #expect(after.status == .ready(orgs: ["acme"]))
        #expect(answered.lists == reads + 1)
    }

    @Test("a reload that cancels the running read ends with the newest answer and no error")
    func reloadReplacesTheRunningRead() async {
        let client = FakeClient(list: added())
        client.script = [.failure(URLError(.cancelled)), added()]
        client.holdsFirstRead = true
        let store = store(client)
        let running = Task { await store.refresh() }
        while !client.isHoldingRead { await Task.yield() }
        running.cancel()
        await store.refresh()
        client.releaseRead()
        await running.value
        #expect(store.status == .ready(orgs: ["acme"]))
    }

    @Test("a request that was cancelled shows no failure and leaves the status as it was", arguments: [CancellationError() as any Error, URLError(.cancelled) as any Error])
    func cancelledRequestChangesNothing(error: any Error) async {
        let client = FakeClient(list: list())
        client.requestAnswer = .failure(error)
        let store = store(client)
        await store.refresh()
        #expect(store.status == .notRequested)
        await store.requestAdd()
        #expect(store.status == .notRequested)
        #expect(!store.isAsking)
    }

    @Test("a request this phone has just made is not undone by a read that began before it and ends after")
    func olderReadDoesNotUndoARequest() async {
        let client = FakeClient(list: list(requests: [key.string]))
        client.script = [list()]
        client.holdsFirstRead = true
        let store = store(client)
        let older = Task { await store.refresh() }
        while !client.isHoldingRead { await Task.yield() }
        await store.requestAdd()
        guard case .waiting = store.status else { Issue.record("should be waiting: \(store.status)"); return }
        client.releaseRead()
        await older.value
        guard case .waiting = store.status else { Issue.record("the older read took the request back: \(store.status)"); return }
    }

    @Test("a refusal that will not mend is shown, and not read again: the node's own words replace an answer that may no longer be true")
    func refusalIsShown() async {
        let client = FakeClient(list: added())
        let store = store(client)
        await store.refresh()
        client.list = .failure(NodeError.http(status: 403, message: "this device is revoked"))
        let before = client.lists
        await store.refresh()
        #expect(store.status == .failed("this device is revoked"))
        #expect(client.lists == before + 1, "a refusal is an answer: asking again does not change it")
        #expect(!store.hasAnswer && !store.isReady)
    }

    @Test("a status that says the request was not judged (busy, too many requests) is asked again and leaves the answer")
    func busyIsNotARefusal() async {
        for status in [408, 425, 429, 500, 503] {
            let client = FakeClient(list: added())
            let store = store(client)
            await store.refresh()
            client.list = .failure(NodeError.http(status: status, message: nil))
            let before = client.lists
            await store.refresh()
            #expect(store.status == .ready(orgs: ["acme"]), "\(status)")
            #expect(client.lists == before + 3, "\(status)")
        }
    }

    @Test("a phone that waits to be approved keeps its code when a read fails")
    func failedReadKeepsTheWaitingCode() async {
        let client = FakeClient(list: list(requests: [key.string]))
        let store = store(client)
        await store.refresh()
        client.list = .failure(NodeError.http(status: 503, message: nil))
        await store.refresh()
        guard case .waiting(let code, _) = store.status else { Issue.record("the waiting state was lost: \(store.status)"); return }
        #expect(code == "a652-124a-fda7")
    }

    @Test("a read that fails is tried again by itself, and the answer of the second try is the status")
    func failedReadIsTriedAgain() async {
        let client = FakeClient(list: added())
        client.script = [.failure(NodeError.http(status: 502, message: nil))]
        let store = store(client)
        await store.refresh()
        #expect(store.status == .ready(orgs: ["acme"]))
        #expect(client.lists == 2)
    }

    @Test("with no answer yet, a read that keeps failing is reported after its tries, and is not an answer")
    func noAnswerYetIsAFailureAndNotACheck() async {
        let client = FakeClient(list: .failure(NodeError.http(status: 502, message: nil)))
        let store = store(client)
        await store.refresh()
        #expect(store.status == .failed("HTTP 502"))
        #expect(client.lists == 3)
        #expect(!store.hasAnswer, "the desk must not say the phone is not added on a failure")
    }

    @Test("a sign-in that is over is not tried again, and does not take back an answer either")
    func signInOverIsFinal() async {
        let client = FakeClient(list: added())
        let store = store(client)
        await store.refresh()
        client.list = .failure(NodeError.sessionExpired)
        let before = client.lists
        await store.refresh()
        #expect(client.lists == before + 1)
        #expect(store.status == .ready(orgs: ["acme"]))
    }

    @Test("only a status the node gave is an answer")
    func answers() async {
        let fresh = store(FakeClient(list: list()))
        #expect(!fresh.hasAnswer, "checking")
        await fresh.refresh()
        #expect(fresh.status == .notRequested && fresh.hasAnswer)
    }

    @Test("a failed read says why")
    func failed() async {
        let store = store(FakeClient(list: .failure(NodeError.http(status: 502, message: nil))))
        await store.refresh()
        #expect(store.status == .failed("HTTP 502"))
    }

    @Test("asking sends the label and this key and shows the code the node answers with")
    func asking() async {
        let client = FakeClient(list: list())
        let store = store(client)
        await store.refresh()
        await store.requestAdd()
        #expect(client.requests.count == 1)
        #expect(client.requests[0].label == "iPhone")
        #expect(client.requests[0].key == key.string)
        #expect(store.status == .waiting(code: "506e-f187-9d74", approval: .atTheNode(command: "agency device-add")))
        #expect(!store.isAsking)
    }

    @Test("a refused request says why and can be tried again")
    func askFails() async {
        let client = FakeClient(list: list(), request: .failure(NodeError.http(status: 400, message: "label is too long")))
        let store = store(client)
        await store.requestAdd()
        #expect(store.status == .failed("label is too long"))
        client.requestAnswer = .success(Fixture.decode(DeviceRequest.self, "device-request"))
        await store.requestAdd()
        #expect(store.status == .waiting(code: "506e-f187-9d74", approval: .atTheNode(command: "agency device-add")))
    }

    @Test("while a request is out, asking again sends nothing more")
    func noDoubleAsk() async {
        let client = FakeClient(list: list())
        client.holdsRequest = true
        let store = store(client)
        let first = Task { await store.requestAdd() }
        await waitUntil { client.isHolding }
        #expect(store.isAsking)
        await store.requestAdd()
        client.release()
        await first.value
        #expect(client.requests.count == 1)
    }

    @Test("after the person adds it, a check turns waiting into ready")
    func becomesReady() async {
        let client = FakeClient(list: list(requests: [key.string]))
        let store = store(client)
        await store.refresh()
        #expect(store.status == .waiting(code: "a652-124a-fda7", approval: .atTheNode(command: "agency device-add")))
        client.list = list(devices: [("acme", key.string)])
        await store.refresh()
        #expect(store.isReady)
    }
}
