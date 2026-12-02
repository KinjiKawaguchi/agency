@testable import AgencyModel
import Foundation
import Testing

@Suite("The words of the talk that carry a meaning")
struct TalkWordsTests {
    @Test("a held reply says that it was held and why, and is never drawn empty")
    func held() {
        #expect(Ja.Talk.held == "この返信は止めました。秘密のような文字列が入っていたためです。中身は出しません。")
    }

    @Test("a state of a message the node gave is said in the glossary's words")
    func states() {
        #expect(Ja.Talk.Message.queued("Lead") == "Leadに届くのを待っています")
        #expect(Ja.Talk.Message.queuedAway("Lead") == "Leadに届くのを待っています。動き出す前に 1 時間たつと、期限切れになります。")
        #expect(Ja.Talk.Message.expired == "届きませんでした(期限切れ)" && Ja.Talk.Message.refused("only the owner writes") == "届きませんでした: only the owner writes")
    }
}
