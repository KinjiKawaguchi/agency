import Foundation

extension Ja {
    /// The goal tab of a unit's page, in the web client's words (`web/src/i18n/ja/unitGoal.ts`).
    public enum UnitGoal {
        public static let title = "目標"
        public static let scope = "目標は、KPI が届くべき値と期限を、チームごとに決めたものです。"
        public static let emptyTitle = "このチームの目標は、まだありません"
        public static let emptyText = "目標は、KPI がいつまでにどの値に届くかを決めたものです。このチームに目標が決まると、KPI の数字の推移と並んで、ここに出ます。"
        public static func target(_ value: String, _ date: String) -> String { "目標 \(value)（\(date)まで）" }
        public static let noTarget = "この KPI の、このチームの目標は、まだありません。"
        public static func above(_ unit: String, _ value: String, _ date: String) -> String { "上のチーム（\(unit)）の目標: \(value)（\(date)まで）" }
        public static let aboutAbove = "上のチームの目標は、参考として出します。下のチームが受け継ぐものではありません。"
        public static let wholeOrg = "組織全体"
        public static let numbersUnread = "KPI の数字を読み込めませんでした。"
        public static let readingsUnread = "読み取りを読み込めませんでした。"
        public static let readingsNone = "このチームのエージェントのチームには、まだどこにも狙いがないため、読み取る対象がありません。"
    }
}
