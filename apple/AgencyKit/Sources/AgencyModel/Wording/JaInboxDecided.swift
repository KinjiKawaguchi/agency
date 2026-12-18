import Foundation

extension Ja.InboxItem {
    /// A recent decision opened to read: the request it answered as it was when it was decided, read only (the web's `desk.inbox.decided`).
    public enum Decided {
        public static let tag = "決定済み"
        public static func decidedAt(_ when: String) -> String { "決定: \(when)" }
        public static let chosen = "あなたの選択"
        public static let yourNote = "あなたの補足"
        public static let yourComment = "あなたのコメント"
        /// The node did not keep the request: a decision made before it kept them, or one for a team it had not read.
        public static let noRequest = "ノードがこのリクエストを残していないため、決めた内容だけを表示しています。"
        public static func unreadable(_ reason: String) -> String { "この決定を読み込めませんでした: \(reason)" }
        public static let missing = "この決定はもうログにありません。ノードが残すのは最新の 500 件です。"
    }
}
