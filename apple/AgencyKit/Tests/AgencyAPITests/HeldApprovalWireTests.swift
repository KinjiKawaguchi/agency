import AgencyProtocol
import Foundation
import Testing
@testable import AgencyAPI

private let baseFields = #""id":"h-1","org":"acme","kind":"setTarget","member":"alice""#
private let unboundFields = #""what":"set the target","receivedAt":"2026-12-17T12:00:00Z""#

/// Changes that must not be read: a good one with a field more, and ones whose own fields are wrong.
private let refusedChanges: [String] = [
    #""later":"x""#, #""newKpi":{"id":"x"}"#, #""changes":["x"]"#, #""label":null"#, #""label":3"#, #""weeklyBudgetUsd":"3""#, #""weeklyBudgetUsd":-1"#, #""weeklyBudgetUsd":4294967296"#,
    #""custody":"browser""#, #""custody":["phone"]"#, #""keyCustody":"unknown""#,
].map { "\(baseFields),\(unboundFields),\($0)" } + [
    #""id":"h-1","org":"acme","kind":"setTarget""#, #""id":"h-1","org":"other","kind":"setTarget","member":"alice""#, #""id":"h-1","org":"acme","kind":"unitChange","member":"alice""#,
    #""id":"h-1","org":"acme","kind":"addKpi","member":"alice""#,
].map { "\($0),\(unboundFields)" } + [baseFields]

@Suite("The terms of approving a held change, read strictly")
struct HeldApprovalWireTests {
    /// Each optional field of a change with a good value, as JSON and as what is digested.
    private static let optional: [(name: String, json: String, value: JSONValue)] = [
        ("label", #""端末 \u202e x""#, "端末 \u{202E} x"), ("device", #""d-a652124afda7""#, "d-a652124afda7"), ("key", #""p256:AAAA""#, "p256:AAAA"), ("keyCustody", #""hardware""#, "hardware"),
        ("team", #""app""#, "app"), ("epic", #""Launch""#, "Launch"), ("kpi", #""activation""#, "activation"), ("replaces", #""signups""#, "signups"), ("unit", #""dev""#, "dev"),
        ("value", #""12.50""#, "12.50"), ("by", #""2027-01-31""#, "2027-01-31"), ("weeklyBudgetUsd", "4294967295", 4_294_967_295), ("custody", #"["hardware","browser"]"#, ["hardware", "browser"]),
    ]

    private func terms(change: String, org: String = "acme", custody: String = "browser", after: String = "2", extra: String = "") throws -> HeldApprovalTerms {
        let text = #"{"org":"\#(org)","root":"r","account":"alice","after":\#(after),"afterDigest":"d","custody":"\#(custody)"\#(extra),"change":{\#(change)}}"#
        return try JSONDecoder().decode(HeldApprovalTerms.self, from: Data(text.utf8))
    }

    @Test("for any subset of its optional fields, what is digested is the change as sent, its hidden characters included, without `what` and `receivedAt`, and the fields to draw are the same ones")
    func everySubset() throws {
        // Every seventh subset of the 13 fields: each field is both there and not there with every other.
        for mask in stride(from: 0, to: 1 << Self.optional.count, by: 7) {
            let chosen = Self.optional.enumerated().filter { mask & (1 << $0.offset) != 0 }.map(\.element)
            let sent = ([baseFields, unboundFields] + chosen.map { #""\#($0.name)":\#($0.json)"# }).joined(separator: ",")
            let change = try terms(change: sent).change
            let named: [JSONValue.Member] = [.init("id", "h-1"), .init("org", "acme"), .init("kind", "setTarget"), .init("member", "alice")]
            let expected = JSONValue.object(named + chosen.map { JSONValue.Member($0.name, $0.value) })
            #expect(try CanonicalJSON.encode(change.json) == CanonicalJSON.encode(expected))
            #expect(Set(change.fields.map(\.field.rawValue)) == Set(["member"] + chosen.map(\.name)))
        }
    }

    @Test("a field this app does not read, a null, a value of another type, a kind it does not approve, a missing field and a change of another org are refused", arguments: refusedChanges)
    func refused(change: String) {
        #expect(throws: (any Error).self) { try terms(change: change) }
    }

    @Test("terms with a field this app does not read, a custody it does not know or no version are refused")
    func refusedTerms() throws {
        let change = baseFields + "," + unboundFields
        _ = try terms(change: change)
        #expect(throws: (any Error).self) { try terms(change: change, extra: #","later":1"#) }
        #expect(throws: (any Error).self) { try terms(change: change, custody: "unknown") }
        #expect(throws: (any Error).self) { try terms(change: change, after: "-1") }
    }

    @Test("the terms are read and the approval is sent on the change's own routes, the approval with the write token and its device as the signer")
    func routes() async throws {
        let transport = ScriptedTransport([
            ("GET /api/orgs/acme/root-changes/h%2F1/approval", json(WireType.heldApprovalTerms)),
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-12-17T12:00:00Z"}"#)),
            ("POST /api/orgs/acme/root-changes/h%2F1/approve", json(#"{"org":"acme","version":3}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        #expect(try await client.heldApprovalTerms(org: "acme", id: "h/1").after == 2)
        let approval = HeldApproval(org: "acme", root: "r", account: "alice", device: "d-1", handle: "h/1", change: "c", after: 2, afterDigest: "a", once: "o", at: "t", ends: "e")
        #expect(try await client.approveHeld(SignedHeldApproval(approval: approval, signature: "c2ln")) == HeldApproved(org: "acme", version: 3))
        let post = try #require(transport.requests.last)
        #expect(post.headers["x-agency-token"] == "w-1")
        #expect(post.body.flatMap { String(data: $0, encoding: .utf8) }
            == #"{"body":{"account":"alice","after":2,"afterDigest":"a","at":"t","change":"c","device":"d-1","ends":"e","handle":"h/1","once":"o","org":"acme","root":"r"},"signature":"c2ln","signer":"d-1"}"#)
    }

    @Test("a node takes approvals when it gives the owner the list of those it signed on, an empty one included")
    func takesApprovals() throws {
        func me(_ extra: String) throws -> Bool {
            try JSONDecoder().decode(Me.self, from: Data(#"{"account":{"id":"alice","label":"A","fingerprint":"f"},"funding":[],"orgs":[]\#(extra)}"#.utf8)).takesApprovals
        }
        #expect(try me(#","rootApprovals":[]"#) && me(#","rootApprovals":[{"org":"acme"}]"#))
        #expect(try !me("") && !me(#","rootApprovals":null"#) && !me(#","rootApprovals":true"#))
    }
}
