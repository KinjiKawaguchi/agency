@testable import AgencyModel
import Foundation
import Testing

/// The sentence under a refused message is the web's (`web/src/i18n/ja/talkRefusal.ts`), letter for letter, but for the name of the device the key is on: the web says the browser.
@Suite("The words of a refusal are the web's")
struct RefusalWordsTieTests {
    private typealias W = Ja.Talk.Refusal

    private static func pairs() -> [(key: String, args: [String], app: String)] {
        [
            ("lead", [], W.lead),
            ("lines.expired", [], W.line(.expired, on: .iPhone)),
            ("lines.takesNone", [], W.line(.takesNone, on: .iPhone)),
            ("lines.ownerOnly", [], W.line(.ownerOnly, on: .iPhone)),
            ("lines.noAgent", [], W.line(.noAgent, on: .iPhone)),
            ("lines.runtime", [], W.line(.runtime(nil), on: .iPhone)),
            ("lines.node", [], W.line(.node, on: .iPhone)),
            ("runtimeBecause", ["署名が合いません"], W.line(.runtime(.signature), on: .iPhone)),
            ("runtimeReasons.signature", [], W.reasonWords(.signature)),
            ("runtimeReasons.device", [], W.reasonWords(.device)),
            ("runtimeReasons.definition", [], W.reasonWords(.definition)),
            ("runtimeReasons.malformed", [], W.reasonWords(.malformed)),
            ("howToFix", [], W.howToFix),
            ("writeAgain", [], W.writeAgain),
            ("seeAgents", [], W.seeAgents),
        ]
    }

    @Test("each word is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("talkRefusal")
        let differences = web.mismatches(Self.pairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the reason of a runtime is told in the web's sentence of that reason, for every reason the web has")
    func reasonSentences() throws {
        let web = try WebWords.named("talkRefusal")
        for reason in MessageRefusal.RuntimeReason.allCases {
            let words = try #require(web.text("runtimeReasons.\(reason.rawValue)"), Comment(rawValue: reason.rawValue))
            let because = try #require(web.text("runtimeBecause", [words]), Comment(rawValue: reason.rawValue))
            #expect(W.line(.runtime(reason), on: .mac) == because)
        }
    }

    @Test("the key's sentence names this device, as the web names the browser: the same sentence but for the name, and never 端末")
    func custody() throws {
        let web = try #require(try WebWords.named("talkRefusal").text("lines.custody"))
        let tail = "の鍵は、このチームが受け付ける場所にありません。"
        #expect(web == "このブラウザ" + tail)
        // A Latin name is set off by a space from the の that follows it, as the design's sentence has it.
        #expect(W.line(.custody, on: .iPhone) == "この iPhone " + tail && W.line(.custody, on: .iPad) == "この iPad " + tail && W.line(.custody, on: .mac) == "この Mac " + tail)
    }
}
