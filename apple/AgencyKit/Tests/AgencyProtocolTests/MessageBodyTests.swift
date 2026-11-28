import Crypto
import Foundation
import Testing
@testable import AgencyProtocol

@Suite("MessageBody")
struct MessageBodyTests {
    private let vectors = Vectors.shared

    private func make(
        id: String = "a0b1c2d3e4f5061728394a5b6c7d8e9f", org: String = "acme", team: String = "app", to: String = "lead",
        text: String = "Where are we?", inReplyTo: String? = nil, account: String = "alice", at: String = "2026-11-24T12:00:00Z"
    ) -> MessageBody {
        MessageBody(id: id, org: org, team: team, to: to, text: text, inReplyTo: inReplyTo, account: account, at: at)
    }

    /// The body of a vector, read from its canonical text.
    private func body(of canonical: String) throws -> MessageBody {
        let json = try JSONParser.parse(Data(canonical.utf8))
        return MessageBody(
            id: json["id"]!.text!, org: json["org"]!.text!, team: json["team"]!.text!, to: json["to"]!.text!, text: json["text"]!.text!,
            inReplyTo: json["inReplyTo"]?.text, account: json["account"]!.text!, at: json["at"]!.text!
        )
    }

    @Test("a message encodes to the vectors' bytes, with and without a reply, and the node's signatures verify over them")
    func vectorsAndSignatures() throws {
        for vector in [vectors.message, vectors.messageWithReply] {
            let message = try body(of: vector.canonical)
            try message.validate()
            let canonical = try CanonicalJSON.encode(message.json)
            #expect(canonical == vector.canonical)
            #expect(Vectors.verifies(vectors.devicePublicKey, signature: vector.signature, kind: "message", canonical: canonical))
        }
        #expect(try body(of: vectors.message.canonical).inReplyTo == nil)
        #expect(try body(of: vectors.messageWithReply.canonical).inReplyTo == "r-7f3a")
    }

    @Test("the P-256 device's signature over a message verifies over our bytes, under the message kind only")
    func p256Signature() throws {
        let key = try DevicePublicKey(string: vectors.messageP256.publicKey)
        let text = try signedText(kind: .message, body: body(of: vectors.messageP256.canonical).json)
        #expect(key.verifies(vectors.messageP256.signature, over: text))
        let asDecision = try signedText(kind: .envelope, body: body(of: vectors.messageP256.canonical).json)
        #expect(!key.verifies(vectors.messageP256.signature, over: asDecision))
    }

    @Test("the kind is part of what is signed: a decision's signature is no message's, and a message's is no decision's")
    func kindIsSigned() throws {
        let canonical = vectors.message.canonical
        #expect(!Vectors.verifies(vectors.devicePublicKey, signature: vectors.message.signature, kind: "envelope", canonical: canonical))
        #expect(!Vectors.verifies(vectors.devicePublicKey, signature: vectors.envelope.signature, kind: "message", canonical: vectors.envelope.canonical))
    }

    @Test("a reply is left out when there is none, never written as an empty one")
    func noReplyIsNoField() throws {
        #expect(try !CanonicalJSON.encode(make().json).contains("inReplyTo"))
        #expect(try CanonicalJSON.encode(make(inReplyTo: "r-1").json).contains("\"inReplyTo\":\"r-1\""))
    }

    @Test("every text the node and the harness take is taken, and every one they refuse is refused", arguments: ["taken", "refused"])
    func sharedTexts(which: String) throws {
        let root = try JSONParser.parse(Data(contentsOf: Vectors.fileURL("testdata/conversation-text.json")))
        if which == "taken" {
            for item in root["taken"]!.items {
                let text = MessageBody.trimmed(item.text!)
                try make(text: text).validate()
            }
        } else {
            for item in root["refused"]!.items {
                let text = item["text"]!.text!
                #expect(MessageBody.problem(in: text) != nil, "\(item["why"]!.text!)")
            }
        }
    }

    @Test("the longest text is 4,000 characters, counted as the node counts them, and one more is refused")
    func length() throws {
        try make(text: String(repeating: "a", count: 4000)).validate()
        try make(text: String(repeating: "\u{1F44D}", count: 4000)).validate()
        #expect(throws: MessageError.textTooLong) { try make(text: String(repeating: "a", count: 4001)).validate() }
    }

    @Test("white space around the words is refused in a signed body: they are trimmed first")
    func trimmedFirst() throws {
        #expect(throws: MessageError.notTrimmed) { try make(text: " hello").validate() }
        #expect(throws: MessageError.notTrimmed) { try make(text: "hello\n").validate() }
        #expect(MessageBody.problem(in: "  hello  ") == nil)
        #expect(MessageBody.trimmed("  hello  ") == "hello")
    }

    @Test("two texts that are canonically equivalent but differ in their scalars are two messages: a signature is over the bytes")
    func scalarsNotCanonicalEquivalence() {
        let composed = "caf\u{E9}", decomposed = "cafe\u{301}"
        #expect(composed == decomposed, "Swift's String == takes them as equal")
        #expect(!MessageBody.isIdentical(composed, decomposed) && MessageBody.isIdentical(composed, "caf\u{E9}"))
        #expect(make(text: composed) != make(text: decomposed) && make(text: composed) == make(text: "caf\u{E9}"))
        #expect(make(text: composed).id == make(text: decomposed).id)
        // Every other field counts too.
        #expect(make(inReplyTo: "r-1") != make(inReplyTo: nil) && make(inReplyTo: "r-1") != make(inReplyTo: "r-2") && make(to: "lead") != make(to: "swe-1"))
    }

    @Test("a body is kept and read back as it was, scalar for scalar, and a reply or none stays so")
    func codable() throws {
        for original in [make(text: "cafe\u{301}"), make(inReplyTo: "r-7f3a")] {
            let read = try JSONDecoder().decode(MessageBody.self, from: JSONEncoder().encode(original))
            #expect(read == original && MessageBody.isIdentical(read.text, original.text) && read.inReplyTo == original.inReplyTo)
        }
    }

    @Test("a target a path could resolve, or that does not fit the rule, is refused", arguments: ["..", ".", "a.b", "a/b", "-a", "_a", "", "a b", String(repeating: "a", count: 121)])
    func target(value: String) {
        #expect(throws: MessageError.malformedTarget) { try make(to: value).validate() }
    }

    @Test("a target of the rule is taken, up to 120 characters", arguments: ["lead", "swe-1", "m-0a1b2c3d4e5f", "A1_b-c", String(repeating: "a", count: 120)])
    func goodTarget(value: String) throws {
        try make(to: value).validate()
    }

    @Test("an id, an org, a team, an account, a reply and a time that are not what the protocol gives are refused")
    func shapes() {
        #expect(throws: MessageError.malformedID(field: "id")) { try make(id: "A0B1").validate() }
        #expect(throws: MessageError.malformedID(field: "org")) { try make(org: "Acme").validate() }
        #expect(throws: MessageError.malformedID(field: "team")) { try make(team: "").validate() }
        #expect(throws: MessageError.malformedID(field: "account")) { try make(account: "a_b").validate() }
        #expect(throws: MessageError.malformedReply) { try make(inReplyTo: "R 1").validate() }
        #expect(throws: MessageError.malformedTime) { try make(at: "yesterday").validate() }
        for notUTC in ["tomorrowZ", "2026-13-45T12:00:00Z", "2026-11-24T12:00:00+09:00", "2026-11-24T12:00:00+00:00", "2026-11-24T12:00:00z"] {
            #expect(throws: MessageError.malformedTime, "\(notUTC)") { try make(at: notUTC).validate() }
        }
        #expect(throws: Never.self) { try make(at: "2026-11-24T12:00:00Z").validate() }
        #expect(throws: MessageError.empty) { try make(text: " \n ").validate() }
    }
}
