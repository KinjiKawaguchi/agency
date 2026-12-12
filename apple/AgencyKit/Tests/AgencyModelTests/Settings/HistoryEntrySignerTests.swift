import Foundation
import Testing

@testable import AgencyAPI
@testable import AgencyModel

@Suite("Whose key signed a version of the org's history")
struct HistoryEntrySignerTests {
    private static let agentLine = "agent scout, with key 3f9c-a1b2 of unit dev, marked by the root’s node"

    private func answer(_ entries: String) throws -> OrgHistoryAnswer {
        try JSONDecoder().decode(OrgHistoryAnswer.self, from: Data(#"{"entries":[\#(entries)]}"#.utf8))
    }

    /// The signer a valid signature has, for a version the test is about something else of.
    private static let rootSigner = #","signedBy":"root key 3f9c""#

    private func entry(signature: String, extra: String = "") -> String {
        #"{"version":2,"at":"2026-12-01T02:14:00Z","signature":"\#(signature)","isKept":true,"changes":["add worker w1"]\#(extra)}"#
    }

    @Test("the signer's line, the unit and the agent are read as the node gave them, with their hidden characters shown")
    func read() throws {
        let given = try answer(entry(signature: "valid", extra: #","signedBy":"\#(Self.agentLine)","unit":"d\#u{202E}ev","agent":"scout","note":"staffing""#)).entries[0]
        #expect(given.signedBy == Self.agentLine && given.agent == "scout")
        #expect(given.unit == "d?ev", "a character that reorders the line is shown as ?")
    }

    @Test("a version an agent's or a unit's key signed is never drawn like one the root signed: each is drawn with the node's own line for its signer")
    func neverLikeTheRoots() {
        let unitLine = "ana, with key 3f9c-a1b2 of unit dev, marked by the root’s node"
        let root = HistoryEntry(version: 2, signature: .valid, signedBy: "root key 3f9c")
        let agent = HistoryEntry(version: 3, signature: .valid, signedBy: Self.agentLine, unit: "dev", agent: "scout")
        let unit = HistoryEntry(version: 4, signature: .valid, signedBy: unitLine, unit: "dev")
        let drawn = [root, agent, unit].map { $0.validSigner.map(Ja.Settings.History.signedBy) }
        #expect(drawn == ["署名した鍵: root key 3f9c", "署名した鍵: \(Self.agentLine)", "署名した鍵: \(unitLine)"], "each is the node's line as it gave it")
        #expect(Set(drawn.compactMap { $0 }).count == 3, "no two kinds read alike")
        #expect(agent.agent == "scout" && unit.unit == "dev" && unit.agent == nil && root.unit == nil && root.agent == nil, "and the fields that tell the kinds apart are kept")
    }

    @Test("a version of the root's names none of them, and none is made up")
    func absent() throws {
        let given = try answer(entry(signature: "valid", extra: #","signedBy":"root key 3f9c""#)).entries[0]
        #expect(given.signedBy == "root key 3f9c" && given.unit == nil && given.agent == nil)
        for signature in ["invalid", "notChecked"] {
            #expect(try answer(entry(signature: signature)).entries[0].signedBy == nil, "a version whose signature is \(signature) has no signer to name")
        }
    }

    @Test("the line is drawn for a valid signature and for no other")
    func validOnly() {
        for (signature, expected) in [(HistoryEntry.Signature.valid, Optional(Self.agentLine)), (.invalid, nil), (.notChecked, nil)] {
            #expect(HistoryEntry(version: 2, signature: signature, signedBy: Self.agentLine).validSigner == expected)
        }
        #expect(HistoryEntry(version: 2, signedBy: Self.agentLine).validSigner == nil, "a version with no signature word names no signer")
        #expect(HistoryEntry(version: 2, signature: .valid).validSigner == nil)
    }

    @Test("a signer, a unit or an agent the node gives empty refuses the whole answer, as the web's does, and one that is a hidden character alone is not empty")
    func emptyName() throws {
        for field in ["signedBy", "unit", "agent"] {
            let empty = (field == "signedBy" ? "" : Self.rootSigner) + #","\#(field)":"""#
            #expect(throws: DecodingError.self, "\(field)") { try answer(entry(signature: "valid", extra: empty)) }
            #expect(throws: DecodingError.self, "\(field) with another entry") { try answer(entry(signature: "valid", extra: Self.rootSigner) + "," + entry(signature: "valid", extra: empty)) }
        }
        #expect(try answer(entry(signature: "valid", extra: #","signedBy":"\#u{202E}""#)).entries[0].signedBy == "?", "a line of one hidden character is drawn as ?, not left out")
    }

    @Test("a version whose signature is valid names who signed it: one that does not, absent or null, refuses the whole answer; a signature that is not valid names none")
    func validNamesItsSigner() throws {
        let unsigned = [entry(signature: "valid"), entry(signature: "valid", extra: #","signedBy":null"#)]
        for one in unsigned {
            #expect(throws: DecodingError.self) { try answer(one) }
            #expect(throws: DecodingError.self, "among entries that are right") { try answer(entry(signature: "valid", extra: Self.rootSigner) + "," + one) }
        }
        let others = [entry(signature: "invalid"), entry(signature: "notChecked"), #"{"version":3,"isKept":false,"changes":[]}"#]
        #expect(try answer(others.joined(separator: ",")).entries.map(\.version) == [2, 2, 3])
        #expect(try answer(entry(signature: "valid", extra: Self.rootSigner)).entries[0].validSigner == "root key 3f9c")
    }

    @Test("a signature word the app does not know refuses the whole answer, and is never read as a valid one")
    func unknownWord() {
        for word in ["trusted", "Valid", "", "unknown"] {
            #expect(throws: DecodingError.self, "\(word)") { try answer(entry(signature: word)) }
        }
        #expect(throws: DecodingError.self) { try answer(entry(signature: "valid", extra: Self.rootSigner) + "," + entry(signature: "verified")) }
    }

    @Test("an answer with such a word is an unreadable read, said plainly, and shows no version")
    @MainActor
    func refusedByTheStore() async throws {
        let source = Scripted(.failure(NodeError.unreadable("a signature word")))
        let store = OrgHistoryStore(source: source)
        await store.refresh(orgs: [try JSONDecoder().decode(OrgRef.self, from: Data(#"{"id":"acme","label":"Acme","isRoot":true,"teams":[]}"#.utf8))])
        #expect(store.readings.count == 1 && store.readings[0].whole == nil)
    }
}

private struct Scripted: OrgHistorySource {
    let result: Result<OrgHistoryAnswer, Error>
    init(_ result: Result<OrgHistoryAnswer, Error>) { self.result = result }
    func me() async throws -> Me { throw NodeError.http(status: 500, message: nil) }
    func orgHistory(org: String, after: Int?) async throws -> OrgHistoryAnswer { try result.get() }
}
