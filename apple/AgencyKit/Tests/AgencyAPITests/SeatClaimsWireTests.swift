import Foundation
import Testing

@testable import AgencyAPI

@Suite("The claims and the claim links on the wire")
struct SeatClaimsWireTests {
    private let session = #"{"writeToken":"w-1","now":"2026-12-25T09:00:00Z"}"#
    private let claimLinkPath = "POST /api/orgs/acme/seats/finance/claim-link"

    private func client(_ transport: ScriptedTransport) -> NodeClient {
        NodeClient(transport: transport, accessToken: { "access-jwt" })
    }

    private func read<T: Decodable>(_ type: T.Type, _ text: String) throws -> T { try JSONDecoder().decode(T.self, from: Data(text.utf8)) }

    private func claims(id: String = "acme.finance", code: String = "1234-5678", prompt: String = "") -> String {
        #"{"claims":[{"id":"\#(id)","org":"acme","seat":"finance","seatLabel":"Fin\u202Eance","deviceLabel":"Fire\u200Bfox","pairingCode":"\#(code)","redeemedAt":"2026-12-25T09:00:00Z"\#(prompt)}]}"#
    }

    @Test("the claims are read with their labels shown and the node's prompt, one it does not say being none")
    func list() async throws {
        let transport = ScriptedTransport([("GET /api/claims", json(claims(prompt: #","screenPrompt":"up""#)))])
        let claim = try #require(try await client(transport).claims().claims.first)
        #expect(claim.seatLabel == "Fin?ance" && claim.deviceLabel == "Fire?fox" && claim.pairingCode == "1234-5678" && claim.screenPrompt == .up)
        #expect(try read(ClaimList.self, claims()).claims.first?.screenPrompt == nil)
        #expect(try read(ClaimList.self, claims(prompt: #","screenPrompt":"soon""#)).claims.first?.screenPrompt == .unknown)
    }

    @Test("a list with a claim whose id is not its org and seat, or with no pairing code, is refused whole")
    func refusedList() {
        #expect(throws: DecodingError.self) { try read(ClaimList.self, claims(id: "acme.sales")) }
        #expect(throws: DecodingError.self) { try read(ClaimList.self, claims(code: "")) }
    }

    @Test("a link is made for one address, with the write token, and the link is in no description of it")
    func link() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(session)),
            (claimLinkPath, json(#"{"link":"https://work.example.com/claim#secret","email":"carol@example.com","localOnly":true}"#)),
        ])
        let made = try await client(transport).makeClaimLink(org: "acme", seat: "finance", email: "carol@example.com")
        #expect(made.link == "https://work.example.com/claim#secret" && made.localOnly)
        #expect(!"\(made) \(String(reflecting: made))".contains("secret"))
        var dumped = ""
        dump(made, to: &dumped)
        #expect(!dumped.contains("secret"))
        let request = try #require(transport.requests.last)
        #expect(request.headers["x-agency-token"] == "w-1")
        #expect(request.body == Data(#"{"email":"carol@example.com"}"#.utf8))
    }

    @Test("a link that is not an address, has a hidden character or is past its bound is refused whole")
    func refusedLink() {
        let long = "https://work.example.com/" + String(repeating: "a", count: 2048)
        for link in ["work.example.com/claim", #"https://work.example.com/\u202Eclaim"#, #"https://work.example.com/a\nb"#, long] {
            #expect(throws: DecodingError.self) { try read(ClaimLink.self, #"{"link":"\#(link)","localOnly":false}"#) }
        }
    }

    @Test("a refused address is thrown with the node's code, and a refusal with none as any other refusal")
    func refusedAddress() async throws {
        let coded = ScriptedTransport([("GET /api/session", json(session)), (claimLinkPath, json(#"{"error":"no","code":"claimEmailIsGuest"}"#, status: 409))])
        await #expect(throws: CodedRefusal(status: 409, code: "claimEmailIsGuest")) {
            try await client(coded).makeClaimLink(org: "acme", seat: "finance", email: "carol@example.com")
        }
        let plain = ScriptedTransport([("GET /api/session", json(session)), (claimLinkPath, json(#"{"error":"no"}"#, status: 409))])
        await #expect(throws: NodeError.http(status: 409, message: "no")) {
            try await client(plain).makeClaimLink(org: "acme", seat: "finance", email: "carol@example.com")
        }
    }

    @Test("a confirm sends the pairing code, and its answer says signed or held")
    func confirm() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(session)),
            ("POST /api/claims/acme.finance/confirm", json(#"{"org":"acme","seat":"finance","version":3}"#)),
            ("POST /api/claims/acme.finance/confirm", json(#"{"pending":"h-1","message":"waits"}"#, status: 202)),
        ])
        let node = client(transport)
        #expect(try await node.confirmClaim("acme.finance", pairingCode: "1234-5678") == .signed)
        #expect(try await node.confirmClaim("acme.finance", pairingCode: "1234-5678") == .held)
        #expect(transport.requests.last?.body == Data(#"{"pairingCode":"1234-5678"}"#.utf8))
        #expect(throws: DecodingError.self) { try read(ClaimConfirmation.self, #"{"org":"acme"}"#) }
    }

    @Test("a refusal of a claim is sent with an empty body")
    func reject() async throws {
        let transport = ScriptedTransport([("GET /api/session", json(session)), ("POST /api/claims/acme.finance/reject", json("", status: 204))])
        try await client(transport).rejectClaim("acme.finance")
        #expect(transport.requests.last?.body == Data("{}".utf8))
    }

    @Test("the members answer gives the open seats, the held changes and whether links are made here")
    func members() throws {
        let answer = try JSONDecoder().decode(OrgPeopleAnswer.self, from: Fixtures.data("org-members"))
        #expect(answer.seats.count == 1 && !answer.seats[0].label.isEmpty)
        #expect(!answer.held.isEmpty && answer.canInvite)
        let elsewhere = try read(OrgPeopleAnswer.self, #"{"org":"acme","members":[],"seats":[],"externals":[]}"#)
        #expect(elsewhere.held.isEmpty && !elsewhere.canInvite)
        #expect(throws: DecodingError.self) { try read(OrgPeopleAnswer.self, #"{"org":"acme","members":[],"externals":[]}"#) }
    }
}
