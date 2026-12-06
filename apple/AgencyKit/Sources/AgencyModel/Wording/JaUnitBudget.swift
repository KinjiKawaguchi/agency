import Foundation

extension Ja {
    /// The 予算 tab of a unit's page: the words are the web's (`i18n/ja/unitBudget.ts`). `UnitBudgetWordsTieTests` ties each word that is built to the web's and lists the ones that are not.
    public enum UnitBudget {
        public static let weekly = "週次予算と使った金額"
        public static func cap(_ amount: String) -> String { "予算 \(amount)" }
        public static func capPercent(_ amount: String) -> String { "予算 \(amount)（100%）" }
        public static func spentTotal(_ amount: String) -> String { "使った \(amount)" }
        public static func spentAgainst(_ cap: String, _ spent: String) -> String { "予算 \(cap) に対して \(spent) を使用" }
        public static func remaining(_ amount: String) -> String { "残り \(amount)" }
        public static func beyond(_ amount: String) -> String { "超えた \(amount)" }
        public static let overSpend = "予算を超えています"
        public static func overSpendDetail(_ cap: String, _ spent: String) -> String { "週次予算 \(cap) に対して、\(spent) 使っています。" }
        public static func since(_ date: String) -> String { "\(date) から" }
        public static let noBudget = "この単位の週次予算は、まだ決まっていません。"
        public static let partial = "読めた金額だけを表示しています。"
        public static let otherOrg = "このノードの答えは、別の組織の予算でした。"
        /// The node's answer had no row for the unit; the web throws a malformed answer, the app says so in words of its own.
        public static let noRow = "このノードの答えに、この単位の予算がありませんでした。"
    }
}
