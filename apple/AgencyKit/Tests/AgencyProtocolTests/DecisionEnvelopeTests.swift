import Foundation
import Testing
@testable import AgencyProtocol

@Suite("DecisionEnvelope")
struct DecisionEnvelopeTests {
    private func make(
        id: String = "00112233445566778899aabbccddeeff", kind: DecisionEnvelope.Kind = .answer,
        org: String = "acme", team: String = "app", target: String = "r-20260101-000000-abcd",
        text: String = "", choice: String? = "a", account: String = "alice", at: String = "2026-11-24T12:00:00Z"
    ) -> DecisionEnvelope {
        DecisionEnvelope(id: id, kind: kind, org: org, team: team, target: target, text: text,
                         choice: choice, account: account, at: at)
    }

    @Test("a choice alone, a choice with a note, and a comment alone are valid")
    func valid() throws {
        try make().validate()
        try make(text: "Go ahead.", choice: "a").validate()
        try make(text: "Please add the migration first.", choice: nil).validate()
        try make(kind: .judge, target: "acme-app#12").validate()
    }

    @Test("a priority is one of the six words, with no text", arguments: ["highest", "high", "medium", "low", "deferred", "none"])
    func priority(word: String) throws {
        try make(kind: .prioritize, target: "app#12", text: "", choice: word).validate()
    }

    @Test("a priority with another word, no choice, or any text is refused as malformed", arguments: [
        ("urgent", ""), ("High", ""), ("", ""), ("high", "a comment"), ("high", " "),
    ])
    func malformedPriority(word: String, text: String) {
        #expect(throws: EnvelopeError.malformedPriority) { try make(kind: .prioritize, target: "app#12", text: text, choice: word).validate() }
    }

    @Test("a priority with no choice is refused as malformed, whatever the text")
    func priorityWithoutChoice() {
        #expect(throws: EnvelopeError.malformedPriority) { try make(kind: .prioritize, target: "app#12", text: "", choice: nil).validate() }
        #expect(throws: EnvelopeError.malformedPriority) { try make(kind: .prioritize, target: "app#12", text: "high", choice: nil).validate() }
    }

    @Test("a new ticket is a title with no priority or one of the five words", arguments: [nil, "", "highest", "high", "medium", "low", "deferred"] as [String?])
    func createTicket(choice: String?) throws {
        try make(kind: .createTicket, target: "app#10", text: "Fix the sign-in link", choice: choice).validate()
    }

    @Test("a title is trimmed before it is counted, and 200 characters are the most", arguments: [
        ("  Fix the link  ", true), (String(repeating: "a", count: 200), true), ("  " + String(repeating: "a", count: 200) + "  ", true),
        (String(repeating: "あ", count: 200), true), (String(repeating: "a", count: 201), false), (String(repeating: "🙂", count: 201), false),
    ])
    func titleLength(title: String, isValid: Bool) {
        if isValid {
            #expect(throws: Never.self) { try make(kind: .createTicket, target: "app#10", text: title, choice: nil).validate() }
        } else {
            #expect(throws: EnvelopeError.malformedTitle) { try make(kind: .createTicket, target: "app#10", text: title, choice: nil).validate() }
        }
    }

    @Test("a title that is empty, or has a line break, a tab, or a character that hides or reorders text, is refused", arguments: [
        "", "   ", "\n", "Fix\nthe link", "Fix\tthe link", "Fix\u{202E}the link", "Fix\u{200B}the link", "Fix\u{0000}the link", "\u{2028}",
    ])
    func malformedTitle(title: String) {
        #expect(throws: EnvelopeError.malformedTitle) { try make(kind: .createTicket, target: "app#10", text: title, choice: nil).validate() }
    }

    @Test("`none` and any other word are no priority of a new ticket")
    func newTicketPriority() {
        for word in ["none", "urgent", "High", " high"] {
            #expect(throws: EnvelopeError.malformedPriority) { try make(kind: .createTicket, target: "app#10", text: "A title", choice: word).validate() }
        }
    }

    @Test("a new ticket names its place by the target rule and carries a time")
    func createTicketTarget() {
        #expect(throws: EnvelopeError.malformedTarget) { try make(kind: .createTicket, target: "owner/repo#10", text: "A title", choice: nil).validate() }
        #expect(throws: EnvelopeError.malformedTime) { try make(kind: .createTicket, target: "app#10", text: "A title", choice: nil, at: "yesterday").validate() }
    }

    @Test("a priority names its ticket by the target rule, and the same words are no priority on an answer")
    func priorityTarget() throws {
        #expect(throws: EnvelopeError.malformedTarget) { try make(kind: .prioritize, target: "owner/repo#12", text: "", choice: "low").validate() }
        #expect(throws: EnvelopeError.malformedTime) { try make(kind: .prioritize, target: "app#12", text: "", choice: "low", at: "yesterday").validate() }
        // `none` and `high` are ordinary choices of an answer; only a `prioritize` reads them as priorities.
        try make(kind: .answer, choice: "none").validate()
        #expect(throws: EnvelopeError.empty) { try make(kind: .answer, text: "", choice: nil).validate() }
    }

    @Test("the kind is written prioritize in the signed body")
    func priorityJSON() throws {
        let body = try CanonicalJSON.encode(make(kind: .prioritize, target: "app#12", text: "", choice: "low").json)
        #expect(body.contains("\"kind\":\"prioritize\""))
        #expect(body.contains("\"payload\":{\"choice\":\"low\",\"text\":\"\"}"))
    }

    @Test("a comment is an answer with text and no choice")
    func commentJSON() throws {
        let comment = make(text: "もう少し待ってください", choice: nil)
        #expect(try CanonicalJSON.encode(comment.json).contains("\"payload\":{\"text\":\"もう少し待ってください\"}"))
        #expect(try !CanonicalJSON.encode(comment.json).contains("choice"))
    }

    @Test("nothing to say is refused: no choice and a text of spaces")
    func empty() {
        #expect(throws: EnvelopeError.empty) { try make(text: "", choice: nil).validate() }
        #expect(throws: EnvelopeError.empty) { try make(text: " \n\u{3000}", choice: nil).validate() }
    }

    @Test("the text is at most 4000 characters, counted as Unicode scalars")
    func textLength() throws {
        try make(text: String(repeating: "あ", count: 4000)).validate()
        #expect(throws: EnvelopeError.textTooLong) { try make(text: String(repeating: "あ", count: 4001)).validate() }
        #expect(throws: EnvelopeError.textTooLong) { try make(text: String(repeating: "🙂", count: 4001)).validate() }
        // 2001 characters as the reader sees them (a letter with a combining accent), 4002 scalars.
        #expect(throws: EnvelopeError.textTooLong) { try make(text: String(repeating: "e\u{301}", count: 2001)).validate() }
    }

    @Test("a choice is 1 to 20 characters")
    func choiceLength() throws {
        try make(choice: String(repeating: "a", count: 20)).validate()
        #expect(throws: EnvelopeError.malformedChoice) { try make(choice: "").validate() }
        #expect(throws: EnvelopeError.malformedChoice) { try make(choice: String(repeating: "a", count: 21)).validate() }
    }

    @Test("ids, target and time have the node's shape", arguments: [
        ("id", "00112233445566778899AABBCCDDEEFF"), ("id", "0011"), ("id", "00112233445566778899aabbccddeeff0"), ("id", "00112233445566778899aabbccddeefg"), ("org", "Acme"), ("org", "-acme"), ("org", ""),
        ("team", "a_b"), ("account", String(repeating: "a", count: 41)),
    ])
    func malformedIDs(field: String, value: String) {
        let envelope = make(
            id: field == "id" ? value : "00112233445566778899aabbccddeeff",
            org: field == "org" ? value : "acme", team: field == "team" ? value : "app",
            account: field == "account" ? value : "alice"
        )
        #expect(throws: EnvelopeError.malformedID(field: field)) { try envelope.validate() }
    }

    @Test("a target of other characters or the wrong length is refused", arguments: ["", "a b", "a/b", "ア", String(repeating: "a", count: 121)])
    func malformedTarget(value: String) {
        #expect(throws: EnvelopeError.malformedTarget) { try make(target: value).validate() }
    }

    @Test("a target may hold letters, digits and ._#-")
    func target() throws {
        try make(target: "Repo.name_1#12-x").validate()
    }

    @Test("a time that is not RFC 3339 is refused", arguments: ["", "yesterday", "2026-11-24", "2026-11-24 12:00:00"])
    func malformedTime(value: String) {
        #expect(throws: EnvelopeError.malformedTime) { try make(at: value).validate() }
    }

    @Test("an envelope id comes from exactly 16 bytes")
    func makeID() {
        #expect(DecisionEnvelope.makeID(randomBytes: [UInt8](repeating: 0xAB, count: 16)) == String(repeating: "ab", count: 16))
        #expect(DecisionEnvelope.makeID(randomBytes: [UInt8](repeating: 1, count: 15)) == nil)
        #expect(DecisionEnvelope.makeID(randomBytes: [UInt8](repeating: 1, count: 17)) == nil)
        #expect(DecisionEnvelope.makeID(randomBytes: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 255]) == "000102030405060708090a0b0c0d0eff")
    }
}

@Suite("Timestamp")
struct TimestampTests {
    @Test("whole seconds in UTC, ending in Z")
    func format() {
        #expect(Timestamp.string(from: Date(timeIntervalSince1970: 1_795_521_600)) == "2026-11-24T12:00:00Z")
        #expect(Timestamp.string(from: Date(timeIntervalSince1970: 1_795_521_600.9)) == "2026-11-24T12:00:00Z")
    }

    @Test("it reads what it writes, fractions, and offsets")
    func parse() {
        #expect(Timestamp.date(from: "2026-11-24T12:00:00Z") == Date(timeIntervalSince1970: 1_795_521_600))
        #expect(Timestamp.date(from: "2026-11-24T12:00:00.5Z") == Date(timeIntervalSince1970: 1_795_521_600.5))
        #expect(Timestamp.date(from: "2026-11-24T21:00:00+09:00") == Date(timeIntervalSince1970: 1_795_521_600))
    }

    @Test("other text is nil", arguments: ["", "2026-11-24", "12:00:00Z", "2026-11-24T12:00:00", "now"])
    func reject(text: String) {
        #expect(Timestamp.date(from: text) == nil)
    }
}
