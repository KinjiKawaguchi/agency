import Foundation

extension Ja {
    /// What the in-app banner says when something new needs the viewer (agency#167).
    public enum News {
        public static func request(team: String, title: String) -> String { "\(team): 「\(title)」があなたを待っています" }
        public static func requests(_ count: Int) -> String { "\(count) 件のリクエストがあなたを待っています" }

        public static func participant(label: String) -> String { "\(label) があなたの返事を待っています" }
        public static func participants(_ count: Int) -> String { "メンバー \(count) 人があなたの返事を待っています" }

        public static func blocked(team: String, title: String, reason: String) -> String { "\(team): 「\(title)」が止まりました (\(reason))" }
        public static func blockedMany(_ count: Int) -> String { "\(count) 件の仕事が止まりました" }

        public static func device(label: String) -> String { "ブラウザやアプリ「\(label)」が追加を待っています" }
        public static func devices(_ count: Int) -> String { "\(count) 個のブラウザやアプリが追加を待っています" }

        /// One decision's news. `title` is the decision's title when the log has one; `reason` is the node's
        /// reason for refusing it.
        public static func decision(title: String?, state: String, reason: String?) -> String {
            let named = title.map { "「\($0)」の決定" } ?? "決定"
            switch state {
            case "applied": return "\(named)が反映されました"
            case "delivered": return "\(named)が届きました"
            case "queued": return "\(named)は保存済みですが、まだ届いていません"
            case "refused": return "\(named)は断られました" + (reason.map { ": \($0)" } ?? "")
            default: return "\(named)に変化がありました"
            }
        }

        public static func decisions(_ count: Int) -> String { "\(count) 件の決定に変化がありました" }
        public static let unknownTitle = "(題名なし)"
        public static let close = "閉じる"
    }
}
