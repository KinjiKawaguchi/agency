import Foundation
import Testing
@testable import AgencyProtocol

/// The Swift bytes must be the bytes the Rust side signed. Each body is built here from its parts,
/// with members out of order on purpose, and has to encode to the vector's canonical JSON.
@Suite("Protocol vectors")
struct VectorTests {
    private let vectors = Vectors.shared

    @Test("a decision envelope encodes to the vector, and its signature verifies over our bytes")
    func envelope() throws {
        let envelope = DecisionEnvelope(
            id: "00112233445566778899aabbccddeeff", kind: .answer, org: "acme", team: "app",
            target: "r-20260101-000000-abcd", text: "", choice: "ア", account: "alice",
            at: "2026-11-24T12:00:00Z"
        )
        try envelope.validate()
        #expect(try CanonicalJSON.encode(envelope.json) == vectors.envelope.canonical)
        let text = try signedText(kind: .envelope, body: envelope.json)
        #expect(text == Data("agency/v1/envelope\n\(vectors.envelope.canonical)".utf8))
        #expect(Vectors.verifies(
            vectors.devicePublicKey, signature: vectors.envelope.signature,
            kind: "envelope", canonical: try CanonicalJSON.encode(envelope.json)
        ))
    }

    @Test("a device change encodes to the vector")
    func deviceChange() throws {
        let body: JSONValue = [
            "op": "add", "org": "acme", "account": "alice", "at": "2026-11-24T12:00:00Z",
            "device": [
                "label": "Laptop", "id": "laptop", "addedAt": "2026-11-24T12:00:00Z",
                "publicKey": .string(vectors.devicePublicKey.base64EncodedString()),
            ],
        ]
        #expect(try CanonicalJSON.encode(body) == vectors.deviceChange.canonical)
        #expect(Vectors.verifies(
            vectors.accountPublicKey, signature: vectors.deviceChange.signature,
            kind: "device", canonical: try CanonicalJSON.encode(body)
        ))
    }

    @Test("an add that states the custody of the device encodes to the node's vector, inside the device, and the node's signature verifies over our bytes")
    func deviceChangeCustody() throws {
        let cases: [(Custody, Vectors.Signed)] = [
            (.hardware, vectors.deviceChangeHardware), (.browser, vectors.deviceChangeBrowser), (.file, vectors.deviceChangeFile),
        ]
        for (custody, vector) in cases {
            let change = DeviceChange(
                org: "acme", account: "alice",
                operation: .add(.init(
                    id: "d-71857d1d2d3d", label: "Tablet", publicKey: "VV9GnCIYjpABW92FuIlnjUWfhr349700lxsQubOFhgk=",
                    addedAt: "2026-11-24T12:00:00Z", custody: custody
                )),
                at: "2026-11-24T12:00:00Z"
            )
            try change.validate()
            let canonical = try CanonicalJSON.encode(change.json)
            #expect(canonical == vector.canonical, Comment(rawValue: custody.rawValue))
            #expect(Vectors.verifies(vectors.devicePublicKey, signature: vector.signature, kind: "device", canonical: canonical), Comment(rawValue: custody.rawValue))
        }
    }

    @Test("an org definition, with Japanese text, an empty list and nesting, encodes to the vector")
    func org() throws {
        let key = JSONValue.string(vectors.accountPublicKey.base64EncodedString())
        let body: JSONValue = [
            "version": 1, "teams": [["node": "https://alice.example", "label": "app", "id": "app", "department": "dev"]],
            "root": ["publicKey": key, "account": "alice"], "revoked": [], "org": "acme", "label": "Acme",
            "at": "2026-11-24T12:00:00Z",
            "people": [["role": "member", "publicKey": key, "label": "Alice", "id": "owner", "department": "dev", "account": "alice"]],
            "departments": [["label": "開発", "id": "dev", "head": "owner"]],
        ]
        #expect(try CanonicalJSON.encode(body) == vectors.org.canonical)
        #expect(Vectors.verifies(
            vectors.accountPublicKey, signature: vectors.org.signature,
            kind: "org", canonical: try CanonicalJSON.encode(body)
        ))
    }

    @Test("every canonical case of the vectors encodes to the Rust side's exact text")
    func canonicalCases() throws {
        #expect(vectors.canonicalCases.count >= 8)
        for item in vectors.canonicalCases {
            #expect(try CanonicalJSON.encode(item.value) == item.canonical, "\(item.name)")
        }
    }

    @Test("a comment-only envelope in Japanese with an emoji, a newline and quotes encodes to the vector and verifies")
    func commentEnvelope() throws {
        let envelope = DecisionEnvelope(
            id: "ffeeddccbbaa99887766554433221100", kind: .answer, org: "acme", team: "app",
            target: "r-20260101-000000-abcd", text: "来週にしてください 🙏\n\"理由\"は別途", choice: nil,
            account: "alice", at: "2026-11-24T12:00:00Z"
        )
        try envelope.validate()
        let canonical = try CanonicalJSON.encode(envelope.json)
        #expect(canonical == vectors.commentEnvelope.canonical)
        #expect(!canonical.contains("choice"))
        #expect(Vectors.verifies(
            vectors.devicePublicKey, signature: vectors.commentEnvelope.signature, kind: "envelope", canonical: canonical
        ))
    }

    @Test("a prioritize envelope encodes to the vector, and the node's signature verifies over our bytes")
    func prioritizeEnvelope() throws {
        let envelope = DecisionEnvelope(
            id: "0f1e2d3c4b5a69788796a5b4c3d2e1f0", kind: .prioritize, org: "acme", team: "app",
            target: "app#12", text: "", choice: "high", account: "alice", at: "2026-11-24T12:00:00Z"
        )
        try envelope.validate()
        let canonical = try CanonicalJSON.encode(envelope.json)
        #expect(canonical == vectors.prioritizeEnvelope.canonical)
        #expect(canonical.contains("\"kind\":\"prioritize\""))
        #expect(Vectors.verifies(vectors.devicePublicKey, signature: vectors.prioritizeEnvelope.signature, kind: "envelope", canonical: canonical))
    }

    @Test("a createTicket envelope encodes to the vector, and the node's signature verifies over our bytes")
    func createTicketEnvelope() throws {
        let envelope = DecisionEnvelope(
            id: "1a2b3c4d5e6f708192a3b4c5d6e7f801", kind: .createTicket, org: "acme", team: "app",
            target: "app#10", text: "Fix the sign-in link", choice: "high", account: "alice", at: "2026-11-24T12:00:00Z"
        )
        try envelope.validate()
        let canonical = try CanonicalJSON.encode(envelope.json)
        #expect(canonical == vectors.createTicketEnvelope.canonical)
        #expect(Vectors.verifies(vectors.devicePublicKey, signature: vectors.createTicketEnvelope.signature, kind: "envelope", canonical: canonical))
    }

    @Test("the kind of a createTicket is part of what is signed: the same body as a priority does not verify with its signature")
    func createTicketKindIsSigned() throws {
        let asPriority = DecisionEnvelope(
            id: "1a2b3c4d5e6f708192a3b4c5d6e7f801", kind: .prioritize, org: "acme", team: "app",
            target: "app#10", text: "Fix the sign-in link", choice: "high", account: "alice", at: "2026-11-24T12:00:00Z"
        )
        let canonical = try CanonicalJSON.encode(asPriority.json)
        #expect(!Vectors.verifies(vectors.devicePublicKey, signature: vectors.createTicketEnvelope.signature, kind: "envelope", canonical: canonical))
    }

    @Test("the kind is part of what is signed: the same body as an answer does not verify with the priority's signature")
    func prioritizeKindIsSigned() throws {
        let asAnswer = DecisionEnvelope(
            id: "0f1e2d3c4b5a69788796a5b4c3d2e1f0", kind: .answer, org: "acme", team: "app",
            target: "app#12", text: "", choice: "high", account: "alice", at: "2026-11-24T12:00:00Z"
        )
        #expect(try CanonicalJSON.encode(asAnswer.json) != vectors.prioritizeEnvelope.canonical)
        #expect(!Vectors.verifies(
            vectors.devicePublicKey, signature: vectors.prioritizeEnvelope.signature,
            kind: "envelope", canonical: try CanonicalJSON.encode(asAnswer.json)
        ))
    }

    @Test("a signature for one kind does not verify as another")
    func kindIsPartOfTheText() {
        #expect(!Vectors.verifies(
            vectors.devicePublicKey, signature: vectors.envelope.signature,
            kind: "device", canonical: vectors.envelope.canonical
        ))
    }

    @Test("the fingerprint and pairing code are the vectors'")
    func fingerprint() {
        #expect(DeviceFingerprint(publicKey: vectors.accountPublicKey).hex == vectors.fingerprint)
        let device = DeviceFingerprint(publicKey: vectors.devicePublicKey)
        #expect(device.pairingCode == vectors.devicePairingCode)
        #expect(device.deviceID == "d-dbc298251c51")
    }
}
