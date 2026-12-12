@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// Why a copy of a team could not be renewed: a code the app knows is said in the app's own words and none of the node's text is drawn; with no code, or one the app does not know,
/// the node's text is drawn, on one line and cut short (`docs/glossary.md`, "Reason code").
@Suite("A copy that could not be renewed says why by the reason's code")
struct ReplicaReasonCodeTests {
    private let now = ISO8601DateFormatter().date(from: "2026-12-02T12:30:00Z")!

    private func notice(read: Bool = true, error: String? = nil, code: String? = nil) throws -> String? {
        let fields = [
            read ? #""fetchedAt":"2026-12-02T12:00:00Z""# : nil,
            #""triedAt":"2026-12-02T12:29:00Z""#,
            error.map { #""error":"\#($0)""# },
            code.map { #""errorCode":"\#($0)""# },
        ].compactMap { $0 }
        let source = try JSONDecoder().decode(TeamSnapshot.Source.self, from: Data(("{\"kind\":\"replica\"," + fields.joined(separator: ",") + "}").utf8))
        return source.staleNotice(now: now)
    }

    private let words: [(code: String, text: String)] = [
        ("couldNotReach", "このノードは、チームのノードから答えを得られませんでした。"),
        ("refused", "チームのノードがエラーを返しました。"),
        ("notServed", "チームのノードは、求めたものを提供していません。"),
        ("badAnswer", "チームのノードが返した答えは、使えませんでした。"),
        ("notAsked", "このノードは、まだチームのノードに問い合わせていません。"),
    ]

    @Test("each code of the list is said in the app's words after the time of the copy, and the node's text is not drawn beside it")
    func eachCode() throws {
        for (code, text) in words {
            let shown = try #require(try notice(error: "node wrote this", code: code))
            #expect(shown == "このチームは 30 分前 に読んだ写しを表示しています。\(text)", Comment(rawValue: code))
            #expect(!shown.contains("node wrote this"), Comment(rawValue: code))
            #expect(try notice(read: false, error: "node wrote this", code: code) == "このチームは、まだ読めていません。\(text)", Comment(rawValue: code))
            #expect(try notice(code: code) == shown, "a code with no text is said the same")
        }
    }

    @Test("with no code the node's text is drawn, as it always was; with no text and no code nothing is said")
    func noCode() throws {
        #expect(try notice(error: "no route") == Ja.Desk.staleCopy(when: "30 分前", reason: "no route"))
        #expect(try notice(read: false, error: "no route") == Ja.Desk.neverRead(reason: "no route"))
        #expect(try notice() == nil)
    }

    @Test("a code the app does not know reads as unknown: the node's text is drawn, and with no text the app says the reason is not known")
    func unknownCode() throws {
        #expect(try notice(error: "newer words", code: "somethingNew") == Ja.Desk.staleCopy(when: "30 分前", reason: "newer words"))
        #expect(try notice(read: false, error: "newer words", code: "unknown") == Ja.Desk.neverRead(reason: "newer words"))
        #expect(try notice(code: "somethingNew") == "このチームは 30 分前 に読んだ写しを表示しています。理由は分かりません。")
        #expect(try notice(read: false, code: "somethingNew") == "このチームは、まだ読めていません。理由は分かりません。")
    }

    @Test("the text of a node is one line cut at 200 characters with an ellipsis, so that a long sentence cannot take the screen")
    func longText() throws {
        let long = String(repeating: "あ", count: 250)
        let shown = try #require(try notice(error: long))
        #expect(shown == Ja.Desk.staleCopy(when: "30 分前", reason: String(repeating: "あ", count: 200) + "…"))
        #expect(!shown.contains(long))
    }

    @Test("a code reads as the case of the list, and an absent one as none")
    func decoding() throws {
        func code(_ json: String) throws -> ReasonCode? {
            guard case .replica(_, _, _, let code) = try JSONDecoder().decode(TeamSnapshot.Source.self, from: Data(json.utf8)) else { Issue.record("should be a replica"); return nil }
            return code
        }
        for known in ReasonCode.allCases where known != .unknown {
            #expect(try code(#"{"kind":"replica","triedAt":"2026-12-02T12:29:00Z","errorCode":"\#(known.rawValue)"}"#) == known)
        }
        #expect(try code(#"{"kind":"replica","triedAt":"2026-12-02T12:29:00Z","errorCode":"timedOut"}"#) == .unknown)
        #expect(try code(#"{"kind":"replica","triedAt":"2026-12-02T12:29:00Z"}"#) == nil)
    }
}
