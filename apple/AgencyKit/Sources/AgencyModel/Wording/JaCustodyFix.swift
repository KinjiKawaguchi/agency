import Foundation

extension Ja.Talk.Refusal {
    /// The sheet 直し方 opens for a key the team does not take (the design of agency#2211): why the device cannot write to agents, and the way to add it again from a device the
    /// team does take. `device` is `この iPhone`, `この iPad` or `この Mac`. It never offers to remove the device before the person says that a device that can add it again is at hand.
    public enum Fix {
        public static func title(_ device: String) -> String { "\(device) では、エージェントに書けません" }
        public static func why(_ device: String) -> String {
            "\(device) の鍵は、ファイルに置かれています。このチームがメッセージを受け取るのは、鍵をハードウェアに置いたブラウザやアプリからだけです。"
        }
        public static func how(_ device: String) -> String {
            "直すには、\(device) を一度外して、ほかのブラウザかアプリから、もう一度追加します。まず、そのブラウザかアプリがあるか見ます。"
        }
        public static let reading = "ブラウザとアプリを読み取っています…"

        /// With one device to add it again from, the question names it; with several the person picks the one that is at hand.
        public static func isAtHand(_ name: String) -> String { "\(name) は、いま、手元にありますか" }
        public static let whichIsAtHand = "いま、手元にあるのは、どれですか"
        public static let yes = "あります"
        public static let no = "ありません"
        public static let noneAtHand = "どれも、手元にありません"

        /// Not now: nothing that can add it again is at hand, or there is none.
        public static let notNowTitle = "いまは、外さないでください"
        public static func removeLeavesNone(_ device: String) -> String {
            "外すと、\(device) は、追加し直すまで署名できません。手元にほかのブラウザやアプリがないと、戻せません。"
        }
        public static func keepsWorking(_ device: String) -> String {
            "外さなければ、\(device) は、これまでどおり使えます。書けないのは、エージェントへのメッセージだけです。"
        }
        public static func comeBack(_ name: String) -> String { "\(name) が手元にあるときに、届かなかったメッセージの「直し方」から、ここへ戻ってください。" }
        public static let comeBackWithOneOfThem = "そのうちの 1 つが手元にあるときに、届かなかったメッセージの「直し方」から、ここへ戻ってください。"

        public static let noneRegistered = "ほかに、鍵をハードウェアに置くブラウザやアプリが、まだありません。いま外すと、署名できるブラウザとアプリが 0 になります。"
        public static func addOneFirst(_ device: String) -> String { "先に、鍵をハードウェアに置く Mac か iPhone を、もう 1 つ追加してください。そのあとで、\(device) を直せます。" }
        public static let toTheList = "署名に使うブラウザとアプリ"

        /// The steps, once a device that can add it again is at hand.
        public static let stepsTitle = "順に直します"
        public static func returnsOnly(_ back: String, left: String) -> String {
            "戻るのは、\(back) だけです。\(left) には戻りません。\(left) で署名するには、\(left) に入っているブラウザかアプリから、あとで追加してください。"
        }
        public static func open(_ name: String) -> String { "\(name) を開く" }
        public static func confirmsThere(_ name: String) -> String { "追加の確認は、\(name) のアプリでします。" }
        public static func remove(_ device: String) -> String { "\(device) を外す" }
        public static func removeLeaves(_ device: String, orgs: String) -> String {
            "\(device) は、入っているすべての組織から外れます（\(orgs)）。追加し直すまで、署名できません。"
        }
        public static func addAgain(from name: String) -> String { "\(name) から、もう一度追加する" }
        public static func compare(_ device: String, _ name: String) -> String { "\(device) に出るコードと、\(name) のコードを見比べます。" }
    }
}
