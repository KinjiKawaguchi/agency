import Foundation

extension Ja {
    /// The home nodes this device knows, and the way to switch between them (agency#117).
    public enum HomeNodes {
        public static let title = "ホームノード"
        public static let switchHeading = "ホームノードを切り替える"
        public static let current = "いま使っているホームノード"
        public static let others = "ほかのホームノード"
        public static let none = "ほかのホームノードはありません。"
        public static let configured = "このノードの設定にあります"
        public static let add = "ホームノードを追加"
        public static let addressField = "アドレス"
        public static let labelField = "名前（なくてもかまいません）"
        public static let addConfirm = "追加する"
        public static let forget = "このアプリから忘れる"
        public static let forgetConfirm = "忘れる"
        public static func forgetExplain(_ host: String) -> String {
            "\(host) のサインインと、このアプリの鍵と、書きかけの下書きと、通知の選びを、このアプリから消します。このホームノードに登録した通知は、先に止めます。ホームノードの署名に使うブラウザとアプリの一覧には、このアプリが残ります。もう一度使うには、サインインとこのアプリの追加が必要です。"
        }
        public static let stopFailedTitle = "通知を止められませんでした"
        public static func stopFailed(_ host: String) -> String {
            "\(host) に、このアプリへの通知を止めるよう伝えられませんでした。このまま進むと、ホームノードの署名に使うブラウザとアプリの一覧からこのアプリを外すまで、通知が届き続けることがあります。"
        }
        public static let forgetAnyway = "それでも忘れる"
        public static let leaveAnyway = "それでも出る"
        public static let cancel = "やめる"
        public static let notificationNotOpened = "通知を開けません"
        /// A tapped notification of a home node this device does not have; the org it is about, when it names one.
        public static func notificationOfAnotherNode(org: String?) -> String {
            org.map { "この通知（組織: \($0)）は、このアプリにないホームノードのものです。" } ?? "この通知は、このアプリにないホームノードのものです。"
        }
        public static let working = "ホームノードに伝えています"
        public static let switchHint = "切り替えると、このホームノードのサインインと鍵はそのまま残ります。"
        public static let signInTitle = "サインインが必要です"
    }
}
