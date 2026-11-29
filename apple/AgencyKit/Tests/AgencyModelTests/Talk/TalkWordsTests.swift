@testable import AgencyModel
import Foundation
import Testing

@Suite("The words of the talk that carry a meaning")
struct TalkWordsTests {
    @Test("a held reply says that it was held and why, and is never drawn empty")
    func held() {
        #expect(Ja.Talk.held == "この返信は保留されました。秘密が含まれているように見えたためです。")
    }

    @Test("a state of a message the node gave is said in the glossary's words")
    func states() {
        #expect(Ja.Talk.Message.queued("Lead") == "Leadに届けています" && Ja.Talk.Message.delivered("Lead") == "Leadに届きました")
        #expect(Ja.Talk.Message.expired == "届きませんでした(期限切れ)" && Ja.Talk.Message.refused("only the owner writes") == "届きませんでした: only the owner writes")
    }
}
