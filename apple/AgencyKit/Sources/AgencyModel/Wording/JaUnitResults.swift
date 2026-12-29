import Foundation

extension Ja {
    /// The results tab of a unit's page, in the web client's words (`web/src/i18n/ja/unitResults.ts`); the words of a number are `Ja.Outcomes`.
    public enum UnitResults {
        public static let title = "KPI"
        public static let scope = "組織全体の数字です。チームごとの数字は、まだありません。"
        public static let emptyTitle = "このチームの成果は、まだありません"
        public static let emptyText = "成果は、目標に対する KPI の数字です。組織に KPI を足して、このチームの目標と数字が入ると、推移がここに出ます。"
        public static let noNumber = "数字は、まだ入っていません。"
    }
}
