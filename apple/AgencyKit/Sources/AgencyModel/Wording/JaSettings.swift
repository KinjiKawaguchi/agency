import Foundation

extension Ja {
    /// The settings: four headings and a row for each screen, from the owner's settings design (the web's are the same names).
    public enum Settings {
        public static let title = "設定"

        // The headings
        public static let security = "セキュリティ"
        public static let connections = "つながり"
        public static let notifications = "通知"
        public static let organization = "組織"
        public static let display = "表示"
        public static let input = "入力"

        // The rows
        public static func title(of row: SettingsRow) -> String {
            switch row {
            case .account: "アカウント"
            case .devices: "署名に使うブラウザとアプリ"
            case .confirm: Ja.InboxItem.confirmRow
            case .recoveryKey: "リカバリーキー"
            case .node: "ホームノード"
            case .speed: "ノードの応答速度"
            case .members: "組織のメンバー"
            case .history: "組織の変更履歴"
            case .plugins: "プラグイン"
            case .notice: "通知とウィジェット"
            case .voice: "声で入力"
            }
        }

        /// The sentence under the title of a screen; the account's screen has none.
        public static func lead(of row: SettingsRow) -> String {
            switch row {
            case .account: ""
            case .devices: "この名前のブラウザとアプリが、あなたの決定に署名できます。"
            case .confirm: "決定に署名する前に、確認の画面を出すかどうかです。"
            case .recoveryKey: "組織の鍵をなくしたときに、組織を取り戻す鍵があるかどうかです。"
            case .node: "あなた専用の窓口です。チームとのやりとりは、すべてここを通ります。"
            case .speed: "ノードが測った速さと、この画面が測った速さです。"
            case .members: "各組織のメンバーと、まだ参加していない人を見ます。招待リンクの作成と承認は、組織の鍵を持つノードでできます。"
            case .history: "ノードが保管している組織の変更を、新しい順に見ます。組織の鍵がいつ署名したか、署名が何を示したか、何を変えたかです。読むだけで、署名の判定は、この画面ではなくノードが行います。"
            case .plugins: "このノードで動かせるプラグインです。入れたものだけが動き、チームに付けられます。外しても、付けたチームと設定は残ります。"
            case .notice: "あなたを待っているリクエストを、知らせる方法です。"
            case .voice: "話した言葉を、入力欄に文字で書き込みます。送るまで、何も送られません。"
            }
        }

        // The values at the right of a row
        public static func devicesCount(_ count: Int) -> String { "\(count) つ" }
        public static let notMeasured = "測定がありません"
        public static let unreadable = "読み込めません"
        public static let loading = "読み込み中"
        public static let on = "オン"
        public static let off = "オフ"
        /// The value of the notifications row when the system keeps the app from telling the owner.
        public static let offInSystem = "システムの設定でオフ"
        public static let unavailable = "使えません"

        // The confirmation's screen
        public static let confirmSwitch = "決める前に、確認の画面を出す"
        public static let confirmShown = "「決める」を押すと、確認の画面が出ます。"
        public static let confirmHidden = "「決める」を押した瞬間に、署名して送ります。ただし、書き直された説明を読んだあとは、この設定にかかわらず確認が出ます。"
        public static let confirmHint = "署名のあとは取り消せません。インボックスで確認の画面の「次回から、この確認を表示しない（設定でいつでも戻せます）」を入れると、ここがオフになります。"
    }
}
