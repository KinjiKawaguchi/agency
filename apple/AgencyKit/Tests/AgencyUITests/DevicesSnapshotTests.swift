#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The devices screen at phone width, from fixtures only.
@MainActor
@Suite("Devices renderings", .serialized)
struct DevicesSnapshotTests {
    private let now = UIFixtures.now
    private let width = Snapshot.phoneWidth

    private func expectFits(_ result: Snapshot.Result, _ name: String, sourceLocation: SourceLocation = #_sourceLocation) {
        #expect(!result.png.isEmpty, "\(name) was not drawn", sourceLocation: sourceLocation)
        #expect(result.size.width == width, "\(name) is \(result.size.width) points wide, the screen is \(width)", sourceLocation: sourceLocation)
    }

    private func list(_ name: String = "device-list") -> DeviceList {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        let data = try! Data(contentsOf: url.appendingPathComponent("testdata/client/\(name).json"))
        return try! JSONDecoder().decode(DeviceList.self, from: data)
    }

    private func content(
        pairing: PairingStore.Status, code: String = "a652-124a-fda7", rows: [DeviceFacts.Row] = [], requests: [DeviceRequest] = [],
        confirming: Set<String> = [], confirmed: [String: String] = [:], held: [String: String] = [:], failures: [String: String] = [:], isAsking: Bool = false,
        plans: [String: DeviceFacts.AddPlan] = [:], lacking: PairingStore.Lacking? = nil
    ) -> DevicesContent {
        DevicesContent(
            code: code, pairing: pairing, isAsking: isAsking, rows: rows, requests: requests, plans: plans, lacking: lacking, isLoaded: true, loadFailure: nil,
            confirming: confirming, confirmed: confirmed, held: held, confirmFailures: failures, now: now, onAdd: {}, onCheck: {}, onConfirm: { _, _ in }
        )
    }

    @Test("this phone before it is added, asking, and waiting with its code")
    func beforeAdded() {
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("devices-not-added", content(pairing: .notRequested), scheme: scheme), "not added (\(scheme))")
        }
        expectFits(Snapshot.capture("devices-waiting", content(pairing: .waiting(code: "a652-124a-fda7", approval: .fromDevices(labels: ["MacBook", "iPad"])))), "waiting")
        expectFits(Snapshot.capture("devices-asking", content(pairing: .notRequested, isAsking: true)), "asking")
    }

    @Test("this phone added: its devices and a device that asks to be added")
    func added() {
        let devices = list()
        let rows = DeviceFacts.rows(devices, ownKey: devices.orgs[0].devices[0].publicKey)
        let requests = DeviceFacts.requestsFromOthers(devices, ownKey: "none")
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("devices-added", content(pairing: .ready(orgs: ["acme"]), code: "dbc2-9825-1c51", rows: rows, requests: requests), scheme: scheme), "added (\(scheme))")
        }
    }

    @Test("a request being confirmed, confirmed, queued, held for the root key, and failed")
    func requestStates() {
        let devices = list()
        let rows = DeviceFacts.rows(devices, ownKey: devices.orgs[0].devices[0].publicKey)
        let requests = DeviceFacts.requestsFromOthers(devices, ownKey: "none")
        let key = requests[0].publicKey
        func shot(_ name: String, confirming: Set<String> = [], confirmed: [String: String] = [:], held: [String: String] = [:], failures: [String: String] = [:]) {
            expectFits(Snapshot.capture(name, content(pairing: .ready(orgs: ["acme"]), code: "dbc2-9825-1c51", rows: rows, requests: requests, confirming: confirming, confirmed: confirmed, held: held, failures: failures)), name)
        }
        shot("devices-confirming", confirming: [key])
        shot("devices-confirmed", confirmed: [key: Ja.Devices.confirmed("iPhone")])
        shot("devices-queued", confirmed: [key: Ja.Devices.queued("node asleep")])
        shot("devices-held", held: [key: RootChangeNotice.approvedHere])
        shot("devices-held-and-failed", held: [key: RootChangeNotice.approvedHere], failures: [key: "HTTP 502"])
        shot("devices-failed", failures: [key: Ja.Devices.codeMismatch])
    }

    @Test("a request that adds in some orgs and waits in others, and one this phone cannot approve, say so before the tap")
    func requestPlans() {
        let devices = list()
        let rows = DeviceFacts.rows(devices, ownKey: devices.orgs[0].devices[0].publicKey)
        let requests = DeviceFacts.requestsFromOthers(devices, ownKey: "none")
        let key = requests[0].publicKey
        let ownKey = devices.orgs[0].devices[0].publicKey
        let partly = DeviceFacts.addPlan(try! JSONDecoder().decode(DeviceList.self, from: Data(
            #"{"orgs":[{"org":"acme","devices":[{"addedAt":"2026-11-24T12:00:00Z","id":"d-o","label":"x","publicKey":"\#(ownKey)"}]},{"org":"beta","devices":[{"addedAt":"2026-11-24T12:00:00Z","id":"d-b","label":"x","publicKey":"other"}]}],"requests":[]}"#.utf8)),
            key: key, ownKey: ownKey)
        #expect(partly.adds == ["acme"] && partly.waits == ["beta"])
        expectFits(Snapshot.capture("devices-plan-adds-and-waits", content(pairing: .ready(orgs: ["acme"]), rows: rows, requests: requests, plans: [key: partly])), "adds and waits")
        let cannot = DeviceFacts.AddPlan(targets: [], waits: ["acme", "beta"])
        expectFits(Snapshot.capture("devices-plan-cannot", content(pairing: .ready(orgs: ["acme"]), rows: rows, requests: requests, plans: [key: cannot])), "cannot approve here")
        // An org of the account with no device yet is added through the home node, beside the org this phone is in.
        let first = DeviceFacts.AddPlan(
            targets: [.init(org: "acme", signer: "d-o")], firsts: [.init(org: "beta", signer: "d-o")], waits: ["gamma"]
        )
        for scheme in [ColorScheme.light, .dark] {
            expectFits(
                Snapshot.capture("devices-plan-first", content(pairing: .ready(orgs: ["acme"]), rows: rows, requests: requests, plans: [key: first]), scheme: scheme), "adds a first device (\(scheme))"
            )
        }
    }

    @Test("the row of the key this app had before it was moved to a new one, while the node still lists it")
    func earlierKeyRow() throws {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        var json = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: url.appendingPathComponent("testdata/client/device-list.json"))) as? [String: Any])
        var orgs = try #require(json["orgs"] as? [[String: Any]])
        var devices = try #require(orgs[0]["devices"] as? [[String: Any]])
        var earlier = devices[0]
        earlier["id"] = "d-earlier-key-1"
        earlier["label"] = "iPhone"
        earlier["publicKey"] = "earlier-public-key"
        devices.append(earlier)
        orgs[0]["devices"] = devices
        json["orgs"] = orgs
        let list = try JSONDecoder().decode(DeviceList.self, from: JSONSerialization.data(withJSONObject: json))
        let rows = DeviceFacts.rows(list, ownKey: list.orgs[0].devices[0].publicKey, earlierKey: "earlier-public-key")
        #expect(rows.filter(\.isEarlierKey).map(\.id) == ["d-earlier-key-1"])
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("devices-earlier-key", content(pairing: .ready(orgs: ["acme"]), code: "dbc2-9825-1c51", rows: rows), scheme: scheme), "earlier key (\(scheme))")
        }
    }

    @Test("this phone in some orgs and not others: the way to ask for the rest, and the request once it is asked")
    func lackingOrgs() {
        for scheme in [ColorScheme.light, .dark] {
            let ask = PairingStore.Lacking(orgs: ["beta", "gamma"], isAsked: false, approval: .fromDevices(labels: ["MacBook"]))
            expectFits(Snapshot.capture("devices-lacking", content(pairing: .ready(orgs: ["acme"]), lacking: ask), scheme: scheme), "lacking (\(scheme))")
            let asked = PairingStore.Lacking(orgs: ["beta"], isAsked: true, approval: .atTheNode(command: PairingStore.defaultCommand))
            expectFits(Snapshot.capture("devices-lacking-asked", content(pairing: .ready(orgs: ["acme"]), lacking: asked), scheme: scheme), "asked (\(scheme))")
        }
        expectFits(Snapshot.capture("devices-lacking-asking", content(pairing: .ready(orgs: ["acme"]), isAsking: true, lacking: .init(orgs: ["beta"], isAsked: false, approval: .atTheNode(command: "x")))), "asking")
    }

    @Test("a very long label and org names wrap and never widen the screen")
    func longNames() throws {
        let long = String(repeating: "とても長い名前のブラウザ", count: 8) + UIFixtures.unbrokenID
        let json = """
        {"orgs":[{"org":"acme","devices":[{"addedAt":"2026-11-24T12:00:00Z","id":"d-a652124afda7","label":"\(long)","publicKey":"k"}]}],
         "requests":[{"deviceId":"d-506ef1879d74","label":"\(long)","pairingCode":"506e-f187-9d74","publicKey":"q","requestedAt":"2026-11-24T12:00:00Z"}]}
        """
        let devices = try JSONDecoder().decode(DeviceList.self, from: Data(json.utf8))
        let view = content(pairing: .ready(orgs: ["acme"]), rows: DeviceFacts.rows(devices, ownKey: "k"), requests: devices.requests)
        expectFits(Snapshot.capture("devices-long", view), "long names")
        expectFits(Snapshot.capture("devices-long", view, scheme: .dark), "long names (dark)")
    }
}
#endif
