import AgencyAPI
import Foundation

extension Ja.Settings {
    /// The screen of the row 組織のメンバー: the people and the agents of each org the viewer holds the root of, and the accounts that only run teams.
    public enum Members {
        public static func people(_ count: Int) -> String { "人 \(count)" }
        public static func peopleAndAgents(people: Int, agents: Int) -> String { "人 \(people)、エージェント \(agents)" }

        public static let peopleHeading = "人"
        public static let noPeople = "この組織に、人はいません。"
        public static let you = "あなた"
        /// What stands at the end of the viewer's own line: the owner reads these people only for an org whose root this node holds, so the viewer holds its root key.
        public static let rootKey = "組織の鍵"
        public static func role(_ role: OrgMember.Role) -> String? {
            switch role {
            case .member: "メンバー"
            case .answerer: "回答のみ"
            case .unknown: nil
            }
        }

        public static let agentsHeading = "エージェント"
        public static func agents(_ count: Int) -> String { "\(count) 体" }
        public static let agentsPointer = "組織の画面で見る"

        public static let nodesHeading = "ノード"
        public static let runsTeamsOnly = "チームを動かすだけ"
        public static let thisNode = "このノード"
        /// The orgs this node holds, at the end of its line: two are joined as the mock joins them, more are listed.
        public static func heldOrgs(_ names: [String]) -> String { names.joined(separator: names.count == 2 ? " と " : "、") }

        public static let unreadable = "読み込めません。"
    }
}
