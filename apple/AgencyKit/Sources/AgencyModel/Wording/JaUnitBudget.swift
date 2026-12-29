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
        public static let noBudget = "このチームの週次予算は、まだ決まっていません。"
        public static let partial = "読めた金額だけを表示しています。"
        public static let otherOrg = "このノードの答えは、別の組織の予算でした。"
        public static let noSpend = "使った金額は、まだ分かりません。"
        public static func differentWeeks(_ names: String) -> String { "\(names)は、ほかと別の週の金額を返したため、合計には足していません。" }
        public static func unread(_ names: String) -> String { "\(names)の使った金額は、ここでは読めません。" }
        public static let breakdown = "使った金額の内訳"
        public static let breakdownHint = "棒の右端は、このチームで使った合計です。"
        public static let ownSpend = "このチーム自身"
        public static func total(_ amount: String) -> String { "合計 \(amount)（100%）" }
        public static func share(_ amount: String, _ total: String) -> String { "合計 \(total) のうち \(amount) を使用" }
        /// Names joined as the web joins them (`Intl.ListFormat('ja')`).
        public static func names(_ names: [String]) -> String { names.joined(separator: "、") }
        public static let subscriptions = "契約"
        public static let allowance = "100%（枠の全部）"
        public static func threshold(_ percent: String) -> String { "しきい値 \(percent)" }
        public static func usageLabel(_ percent: String) -> String { "枠の \(percent) を使用" }
        public static func thresholdLabel(_ used: String, _ threshold: String) -> String { "枠の \(used) を使用、しきい値は \(threshold)" }
        public static let thisNode = "このノード"
        public static let home = "ホーム"
        public static let readableLess = "読めます（使用量とリセットだけ）"
        public static let unreadable = "読めません"
        public static let notShared = "共有されていません"
        public static let notSupported = "対応していません"
        public static let couldNotRead = "読み込めませんでした。"
        public static let notShown = "このノードは、使用状況を見せない設定です。"
        public static func cannotShare(_ release: String) -> String { "\(release) は、契約を共有できません。" }
        public static let noSubscriptions = "このノードで表示する契約はありません。"
        public static let unavailable = "このノードの契約を読み込めませんでした。"
        public static let allocation = "予算の配分"
        public static let notSet = "未設定"
        public static func unitCap(_ amount: String) -> String { "このチームの予算 \(amount)" }
        public static func unitCapPercent(_ amount: String) -> String { "このチームの予算 \(amount)（100%）" }
        public static func givenTotal(_ amount: String) -> String { "配った合計 \(amount)" }
        public static let allocationEmpty = "このチームの予算が決まると、下のチームへの配分が、ここで見えます。"
        public static let allocationUncapped = "このチームの週次予算は、まだ決まっていません。棒の右端は、下のチームに配った合計です。"
        public static func allocationWithin(_ cap: String, _ given: String, _ rest: String) -> String {
            "このチームの週次予算 \(cap) のうち、\(given) を下のチームに配っています。残り \(rest)。右の % は、このチームの予算に対する割合です。"
        }
        public static func allocationOver(_ cap: String, _ given: String) -> String {
            "このチームの週次予算 \(cap) に対して、下のチームに \(given) を配っています。右の % は、このチームの予算に対する割合です。"
        }
        public static let overAllocation = "配った分が、このチームの予算を超えています"
        public static func overAllocationDetail(_ given: String, _ cap: String) -> String { "下のチームの予算の合計 \(given)、このチームの予算 \(cap)。" }
        /// The node's answer had no row for the unit; the web throws a malformed answer, the app says so in words of its own.
        public static let noRow = "このノードの答えに、このチームの予算がありませんでした。"
    }
}
