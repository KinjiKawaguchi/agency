@testable import AgencyModel
import Testing

@Suite("The words of a decision that did not get through")
struct OutboxWordingTests {
    @Test("a reason is shown as given, and the buttons and the sentence under them are the web's")
    func words() {
        #expect(Ja.Outbox.sendAgain == "もう一度送る" && Ja.Outbox.discard == "破棄")
        #expect(Ja.InboxItem.decidedFailed == "送信できませんでした" && Ja.InboxItem.resend == "再送信" && Ja.InboxItem.discard == "破棄")
        #expect(Ja.InboxItem.decidedRefused == "ノードが決定を受け付けませんでした。")
        #expect(Ja.InboxItem.discardNote == "破棄すると、書いた内容つきでリクエストが一覧に戻ります。")
        #expect(Ja.InboxItem.failedNote == "ホームノードに届きません。破棄すると、書いた内容つきでリクエストが一覧に戻ります。")
        #expect(Ja.Outbox.notKept == "このアプリに決定を残せなかったため、送っていません。もう一度お試しください。")
        #expect(Ja.Outbox.signInEnded == "サインインが切れています。サインインし直すと、続きを送ります。")
        #expect(Ja.Recent.chose("承認する") == "「承認する」を選びました。", "the log's own sentence")
    }
}
