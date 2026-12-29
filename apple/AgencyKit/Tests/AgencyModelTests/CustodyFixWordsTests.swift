@testable import AgencyModel
import Testing

/// The sentences of the sheet 直し方 opens, as the owner's design (agency#2211) has them. They are the app's own: the web has a sheet for the browser only.
@Suite("The words of the way to fix a key the team does not take")
struct CustodyFixWordsTests {
    private typealias Fix = Ja.Talk.Refusal.Fix
    private let phone = "この iPhone"

    @Test("why, how, and the question, with the name of the device")
    func asking() {
        #expect(Fix.title(phone) == "この iPhone では、エージェントに書けません")
        #expect(Fix.why(phone) == "この iPhone の鍵は、ファイルに置かれています。このチームがメッセージを受け取るのは、鍵をハードウェアに置いたブラウザやアプリからだけです。")
        #expect(Fix.how(phone) == "直すには、この iPhone の登録を一度解除して、ほかのブラウザかアプリから、もう一度登録します。まず、そのブラウザかアプリがあるか見ます。")
        #expect(Fix.isAtHand("iPad") == "iPad は、いま、手元にありますか" && Fix.yes == "あります" && Fix.no == "ありません")
        #expect(Fix.whichIsAtHand == "いま手元にあるのはどれですか" && Fix.noneAtHand == "どれも、手元にありません")
    }

    @Test("when it is not the time to remove it: the title, why, what still works, and where to come back from")
    func notNow() {
        #expect(Fix.notNowTitle == "いまは、登録を解除しないでください")
        #expect(Fix.removeLeavesNone(phone) == "登録を解除すると、この iPhone は、登録し直すまで署名できません。手元にほかのブラウザやアプリがないと、戻せません。")
        #expect(Fix.keepsWorking(phone) == "登録を解除しなければ、この iPhone は、これまでどおり使えます。書けないのは、エージェントへのメッセージだけです。")
        #expect(Fix.comeBack("iPad") == "iPad が手元にあるときに、届かなかったメッセージの「直し方」から、ここへ戻ってください。")
        #expect(Fix.comeBackWithOneOfThem == "そのうちの 1 つが手元にあるときに、届かなかったメッセージの「直し方」から、ここへ戻ってください。")
        #expect(Fix.noneRegistered == "ほかに、鍵をハードウェアに置くブラウザやアプリが、まだありません。いま登録を解除すると、署名できるブラウザとアプリが 0 になります。")
        #expect(Fix.addOneFirst(phone) == "先に、鍵をハードウェアに置く Mac か iPhone を、もう 1 つ登録してください。そのあとで、この iPhone を直せます。")
        #expect(Fix.toTheList == "署名に使うブラウザとアプリ")
    }

    @Test("the steps, with the orgs it comes back to and the ones it does not")
    func steps() {
        #expect(Fix.stepsTitle == "順に直します")
        #expect(Fix.returnsOnly("acme", left: "beta") == "戻るのは、acme だけです。beta には戻りません。beta で署名するには、beta に入っているブラウザかアプリから、あとで登録してください。")
        #expect(Fix.open("iPad") == "iPad を開く" && Fix.confirmsThere("iPad") == "登録の確認は、iPad のアプリでします。")
        #expect(Fix.remove(phone) == "この iPhone の登録を解除")
        #expect(Fix.removeLeaves(phone, orgs: "acme、beta") == "この iPhone は、入っているすべての組織での登録が解除されます（acme、beta）。登録し直すまで、署名できません。")
        #expect(Fix.addAgain(from: "iPad") == "iPad から、もう一度登録する" && Fix.compare(phone, "iPad") == "この iPhone に出るコードと、iPad のコードを見比べます。")
    }

    @Test("no word says 端末, and no sentence offers to remove before a device is at hand")
    func rules() {
        let words = [Fix.title(phone), Fix.why(phone), Fix.how(phone), Fix.removeLeavesNone(phone), Fix.keepsWorking(phone), Fix.noneRegistered, Fix.addOneFirst(phone), Fix.stepsTitle]
        #expect(words.allSatisfy { !$0.contains("端末") })
        #expect(![Fix.notNowTitle, Fix.removeLeavesNone(phone), Fix.keepsWorking(phone), Fix.noneRegistered, Fix.addOneFirst(phone)].contains { $0.contains(Fix.remove(phone)) })
    }
}
