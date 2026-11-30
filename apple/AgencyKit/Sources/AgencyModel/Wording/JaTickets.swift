import AgencyAPI
import Foundation

extension Ja {
    /// The screen of all the work, in the web client's words (`web/src/i18n/ja/tickets.ts`) and the glossary's names: チケット, エピック,
    /// 優先度, 後回し.
    public enum Tickets {
        public static let title = "チケット"
        public static let lead = "組織のすべてのエピックとその子チケット、どのエピックにも属さないチケットを、各チームのハーネスがボードから読んだとおりに表示します。作業を配る順である優先度の順に並びます。"
        public static let empty = "チケットを返したチームはありません。"
        public static let epics = "エピック"
        public static let withoutEpic = "エピックに属さないチケット"
        public static func finished(_ count: Int) -> String { "完了したエピック(\(count))" }
        /// A group's tickets that are not done, folded to their count when there are many; and its done ones, folded to theirs.
        public static func open(_ count: Int) -> String { "未完了(\(JaFormat.integer(count)))" }
        public static func done(_ count: Int) -> String { "完了(\(JaFormat.integer(count)))" }
        public static let notHandedOut = "配られません"
        public static func fromEpic(_ priority: String) -> String { "\(priority)(エピックから)" }
        public static func progress(done: Int, total: Int) -> String { "\(total) 件中 \(done) 件完了" }
        public static let noChildren = "子チケットはまだありません。"
        public static func team(_ team: String) -> String { "チーム \(team)" }
        public static func heldBy(_ who: String) -> String { "担当 \(who)" }
        public static let unheld = "担当なし"
        public static func points(_ points: Int) -> String { "\(points) ポイント" }
        public static let pullRequests = "開いているプルリクエスト"
        public static let teamsMissing = "次のチームのチケットはここにありません:"
        public static func missing(team: String, reason: String) -> String { "\(team): \(reason)" }
        public static func stale(readAt: String, reason: String) -> String { "\(readAt) に読んだ内容です。読み直せませんでした: \(reason)" }
        public static func unreadable(_ reason: String) -> String { "この組織のチケットを読み込めませんでした: \(reason)" }

        public static func group(_ group: TicketGroup) -> String {
            switch group {
            case .priority(let priority): Self.priority(priority)
            case .none: "優先度なし"
            }
        }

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

        public static func status(_ status: TicketStatus) -> String {
            switch status {
            case .backlog: "バックログ"
            case .next: "次"
            case .inProgress: "進行中"
            case .release: "リリース"
            case .done: "完了"
            case .unknown: "この画面が知らない状態"
            }
        }
    }
}
