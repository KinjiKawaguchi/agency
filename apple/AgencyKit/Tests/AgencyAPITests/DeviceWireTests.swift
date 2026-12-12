import Foundation
import Testing
import AgencyProtocol
@testable import AgencyAPI

@Suite("Devices on the wire")
struct DeviceWireTests {
    @Test("the approval of a first device goes to its own route, with the write token, and the changes of a device that is added go to the other")
    func routes() async throws {
        let phone = Date(timeIntervalSince1970: 1_795_521_000)
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/devices/first", json(#"{"outcome":"applied"}"#)), ("POST /api/devices/changes", json(#"{"outcome":"applied"}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" }, clock: { phone })
        try await client.refreshSession()
        let change = DeviceChange(
            org: "beta", account: "alice", operation: .add(.init(id: "d-506ef1879d74", label: "iPad", publicKey: "p256:k", addedAt: "2026-11-24T12:00:00Z")), at: "2026-11-24T12:00:00Z"
        )
        let signed = SignedDeviceChange(change: change, signer: "d-1", signature: "c2ln")
        _ = try await client.submitFirstDeviceChange(signed)
        _ = try await client.submitDeviceChange(signed)
        let posts = transport.requests.filter { $0.method == "POST" }
        #expect(posts.map(\.path) == ["/api/devices/first", "/api/devices/changes"])
        #expect(posts.allSatisfy { $0.headers["x-agency-token"] == "w-1" })
        #expect(posts[0].body == posts[1].body, "the same signed change, whichever route takes it")
    }

    @Test("the device list: devices per org and the requests that wait")
    func deviceList() throws {
        let list = try JSONDecoder().decode(DeviceList.self, from: Fixtures.data("device-list"))
        #expect(list.orgs.count == 1)
        #expect(list.orgs[0].org == "acme")
        #expect(list.orgs[0].devices.map(\.id) == ["d-dbc298251c51"])
        #expect(list.orgs[0].devices[0].label == "Laptop")
        #expect(list.requests.map(\.pairingCode) == ["506e-f187-9d74"])
        #expect(list.requests[0].deviceId == "d-506ef1879d74")
    }

    @Test("a device request")
    func deviceRequest() throws {
        let request = try JSONDecoder().decode(DeviceRequest.self, from: Fixtures.data("device-request"))
        #expect(request.label == "iPhone")
        #expect(request.pairingCode == "506e-f187-9d74")
        #expect(request.requestedAt.text == "2026-11-24T12:00:00Z")
    }

    @Test("where a device's key is kept is read as the node says it, none when it says none, and a word this app does not know is unknown")
    func custody() throws {
        func device(_ custody: String?) throws -> Device {
            let member = custody.map { #","custody":"\#($0)""# } ?? ""
            return try JSONDecoder().decode(Device.self, from: Data(#"{"id":"d-1","label":"x","publicKey":"k","addedAt":"2026-11-24T12:00:00Z"\#(member)}"#.utf8))
        }
        #expect(try device("hardware").custody == .hardware && device("browser").custody == .browser && device("file").custody == .file)
        #expect(try device(nil).custody == nil, "a device added before the field has none")
        #expect(try device("tpm").custody == .unknown)
        let list = try JSONDecoder().decode(DeviceList.self, from: Fixtures.data("device-list"))
        #expect(list.orgs[0].devices[0].custody == .hardware, "the node records the custody a device was added with")
    }

    @Test("a request says where its key is kept when the node gave it")
    func requestCustody() throws {
        func request(_ custody: String?) throws -> DeviceRequest {
            var object = try #require(JSONSerialization.jsonObject(with: Fixtures.data("device-request")) as? [String: Any])
            if let custody { object["custody"] = custody }
            return try JSONDecoder().decode(DeviceRequest.self, from: JSONSerialization.data(withJSONObject: object))
        }
        #expect(try request("hardware").custody == .hardware && request("tpm").custody == .unknown && request(nil).custody == nil)
    }

    private func request(via: String?) throws -> DeviceRequest {
        var object = try #require(JSONSerialization.jsonObject(with: Fixtures.data("device-request")) as? [String: Any])
        if let via { object["via"] = try JSONSerialization.jsonObject(with: Data(via.utf8), options: .fragmentsAllowed) } else { object["via"] = nil }
        return try JSONDecoder().decode(DeviceRequest.self, from: JSONSerialization.data(withJSONObject: object))
    }

    @Test("how a request reached the node is read as the node says it: through Access with an address, through OIDC with a subject, or locally")
    func via() throws {
        let access = try #require(try request(via: #"{"kind":"access","email":"alice@example.com"}"#).via)
        #expect(access.kind == .access && access.email == "alice@example.com" && access.subject == nil)
        let oidc = try #require(try request(via: #"{"kind":"oidc","subject":"sub-1"}"#).via)
        #expect(oidc.kind == .oidc && oidc.subject == "sub-1" && oidc.email == nil)
        let local = try #require(try request(via: #"{"kind":"local"}"#).via)
        #expect(local.kind == .local && local.email == nil && local.subject == nil)
    }

    @Test("a request kept before the node wrote it has none, and the node's own list says how each one reached it")
    func viaMissing() throws {
        #expect(try request(via: nil).via == nil)
        let list = try JSONDecoder().decode(DeviceList.self, from: Fixtures.data("device-list"))
        #expect(list.requests[0].via?.kind == .local)
    }

    @Test("a kind this app does not know is unknown with no address, and a form it cannot read costs only that field")
    func viaUnknown() throws {
        for text in [#"{"kind":"saml","email":"a@example.com","subject":"s"}"#, #"{"email":"a@example.com"}"#, #"{"kind":7}"#, #""local""#, #"[1]"#] {
            let via = try #require(try request(via: text).via, Comment(rawValue: text))
            #expect(via.kind == .unknown && via.email == nil && via.subject == nil, Comment(rawValue: text))
        }
    }

    @Test("an address on a kind that has none is not read, and what people wrote is shown without its hidden characters")
    func viaShown() throws {
        let stray = try #require(try request(via: #"{"kind":"local","email":"a@example.com","subject":"s"}"#).via)
        #expect(stray.email == nil && stray.subject == nil)
        let hidden = try #require(try request(via: #"{"kind":"access","email":"al\u202Ece@example.com"}"#).via)
        #expect(hidden.email == "al?ce@example.com")
    }

    @Test("a renamed required field fails", arguments: ["pairingCode", "deviceId", "publicKey", "requests"])
    func required(field: String) throws {
        let text = try Fixtures.text("device-list").replacingOccurrences(of: "\"\(field)\"", with: "\"renamed\"")
        #expect(throws: DecodingError.self) { try JSONDecoder().decode(DeviceList.self, from: Data(text.utf8)) }
    }
}
