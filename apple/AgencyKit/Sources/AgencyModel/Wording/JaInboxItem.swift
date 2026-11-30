import Foundation

extension Ja {
    /// One request of the inbox, open: its heading, the box to decide, and its posts (the web's `desk.inbox.detail`, `box`, `thread` and `confirm.chose`).
    public enum InboxItem {
        public static func from(_ name: String, when: String) -> String { "\(name) から · \(when)" }
        public static func blocked(_ count: Int) -> String { "メンバー \(count) 人が、これが決まるまで先に進めません" }
        public static let you = "あなた"
        public static let nothingOpen = "一覧から、1 件を開いてください。"

        // The box to decide
        public static let options = "選択肢"
        public static let recommended = "起案者のおすすめ"
        public static let replyLabel = "返信（選ばずに書いてもよい）"
        public static func commentLabel(from name: String) -> String {
            "コメント（任意）。質問も、ここに書きます。決めずに送ると、\(name) に届き、返信を待ちます。決めるときに書くと、補足になります。"
        }
        public static let decide = "決める"
        public static let reply = "返信する"
        public static func decideWith(_ option: String) -> String { "「\(option)」で決める" }
        public static func replyWith(_ option: String) -> String { "「\(option)」で返信する" }
        public static let comment = "コメントを送る"
        public static let needOption = "決めるには、選択肢を選んでください。"
        public static func chose(_ choice: String) -> String { "「\(choice)」を選びました。" }

        // The bar at the bottom, and the sheet it opens
        public static let barLabel = "決める・コメント"
        public static let decideOrComment = "決める・コメントする"
        public static let barComment = "コメント"
        public static let sheetTitle = "決める"
        public static let close = "閉じる"

        // What was decided lately
        public static let decidedFailed = "送信できませんでした"
        public static let resend = "再送信"
        public static let discard = "破棄"
        public static let failedNote = "ホームノードに届きません。破棄すると、書いた内容つきでリクエストが一覧に戻ります。"
        public static let signInEnded = "サインインが切れています。サインインし直すと、続きを送ります。"

        // The posts
        public static let threadLabel = "説明と返信、新しいものが上"
        public static let jumpToFirst = "最初の説明へ ↓"
        public static func showOlder(_ count: Int) -> String { "さらに古い \(count) 件を表示" }
        public static let foldOlder = "古い投稿をたたむ"
    }
}
