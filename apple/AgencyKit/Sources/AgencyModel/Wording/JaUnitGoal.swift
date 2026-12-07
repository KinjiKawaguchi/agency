import Foundation

extension Ja {
    /// The goal tab of a unit's page, in the web client's words (`web/src/i18n/ja/unitGoal.ts`).
    public enum UnitGoal {
        public static let title = "目標"
        public static let scope = "目標は、KPI が届くべき値と期限を、単位ごとに決めたものです。"
        public static let emptyTitle = "この単位の目標は、まだありません"
        public static let emptyText = "目標は、KPI がいつまでにどの値に届くかを決めたものです。この単位に目標が決まると、KPI の数字の推移と並んで、ここに出ます。"
        public static func target(_ value: String, _ date: String) -> String { "目標 \(value)（\(date)まで）" }
        public static let noTarget = "この KPI の、この単位の目標は、まだありません。"
        public static func above(_ unit: String, _ value: String, _ date: String) -> String { "上の単位（\(unit)）の目標: \(value)（\(date)まで）" }
        public static let aboutAbove = "上の単位の目標は、参考として出します。下の単位が受け継ぐものではありません。"
        public static let wholeOrg = "組織全体"
        public static let numbersUnread = "KPI の数字を読み込めませんでした。"
        public static let readingsUnread = "読み取りを読み込めませんでした。"
        public static let readingsNone = "この単位のどのチームにも、まだ狙いがないため、読み取る対象がありません。"
    }
}
