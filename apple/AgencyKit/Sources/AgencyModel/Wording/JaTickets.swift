import AgencyAPI
import Foundation

extension Ja {
    /// What the tasks say of a read and of a priority, in the web client's words (`web/src/i18n/ja/tickets.ts`) and the glossary's names: タスク, プロジェクト,
    /// 優先度, 後回し.
    public enum Tickets {
        public static func stale(readAt: String, reason: String) -> String { "\(readAt) に読んだ内容です。読み直せませんでした: \(reason)" }
        public static func unreadable(_ reason: String) -> String { "この組織のタスクを読み込めませんでした: \(reason)" }

        public static func priority(_ priority: TicketPriority) -> String {
            switch priority {
            case .highest: "最優先"
            case .high: "高"
            case .medium: "中"
            case .low: "低"
            case .deferred: "後回し"
            case .unknown: "この画面が知らない優先度"
            }
        }
    }
}
