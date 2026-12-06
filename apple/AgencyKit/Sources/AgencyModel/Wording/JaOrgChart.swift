import Foundation

extension Ja {
    /// The words of the org chart.
    public enum OrgChart {
        public static let title = "組織図"
        public static let org = "組織"
        public static let whole = "組織全体に戻る"
        public static let noHead = "部長はいません"
        public static let you = "あなた"
        public static let answerer = "回答のみ"
        public static let teamUnavailable = "このチームを読み込めませんでした"
        public static let noOrgs = "まだどの組織にも入っていません。"
        public static let account = "アカウント"
        public static let organization = "組織"
        public static let department = "部署"
        public static let team = "チーム"
        public static let member = "組織のメンバー"

        /// A screen linked from a team's heading, named for what it shows: all of it, not the team's.
        public static func everything(_ screen: String) -> String { "\(screen)（すべて）" }
    }
}
