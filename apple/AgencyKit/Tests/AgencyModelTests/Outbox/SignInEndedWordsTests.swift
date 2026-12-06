@testable import AgencyModel
import Foundation
import Testing

/// What is said when the sign-in ended before a decision or a message was signed: nothing was signed, kept or sent, so nothing is promised to be sent after the sign-in (the web's
/// `decided.signInEnded` is for a decision that is kept and waits for it, and the iPhone says that one in the web's words).
@Suite("The sign-in sentence of what could not be signed")
struct SignInEndedWordsTests {
    private static let old = "サインインが切れています。サインインし直すと、続きを送ります。"

    @Test("its first sentence is the web's, and no word of it promises a send")
    func notAPromise() throws {
        let web = try #require(try WebWords.named("inbox").text("decided.signInEnded"))
        let firstOfWeb = try #require(web.split(separator: "。", omittingEmptySubsequences: true).first).description + "。"
        for sentence in [Ja.Outbox.signInEndedUnsent, Ja.Talk.Composer.signInEnded] {
            #expect(sentence.hasPrefix(firstOfWeb), "the sentence starts as the web's does")
            #expect(sentence != Self.old && !sentence.contains("続き") && !sentence.contains("送ります"), "it does not promise a send after the sign-in")
            #expect(sentence.contains("何も送っていません。"), "it says that nothing was sent")
            #expect(sentence.contains("サインインし直して、もう一度"), "it says what to do")
        }
    }

    @Test("a decision says to decide again and a message to send again, and the message's words are said to stay")
    func eachSaysItsOwn() {
        #expect(Ja.Outbox.signInEndedUnsent.hasSuffix("もう一度決定してください。"))
        #expect(Ja.Talk.Composer.signInEnded.contains("もう一度送ってください。") && Ja.Talk.Composer.signInEnded.hasSuffix("書いた内容は、そのまま残っています。"))
    }

    @Test("the web's sentence for a kept decision is still the one the kept decision says")
    func keptDecisionKeepsTheWebs() throws {
        let web = try #require(try WebWords.named("inbox").text("decided.signInEnded"))
        #expect(web.contains("この決定を送ります"), "the web's sentence is for a decision that waits to be sent")
        #expect(Ja.InboxItem.decidedSignInEnded == web, "the iPhone says it as the web does for a kept decision")
    }
}
