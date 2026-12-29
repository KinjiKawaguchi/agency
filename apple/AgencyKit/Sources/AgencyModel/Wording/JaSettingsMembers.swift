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

        public static let claimsHeading = "承認待ち"
        public static let claimCode = "相手の画面の照合コード"
        public static let claimConfirm = "承認する"
        public static let claimReject = "断る"
        public static let claimFailed = "送れませんでした。"
        public static let claimsUnread = "承認待ちを読み込めませんでした。"
        public static let claimsRetry = "もう一度試す"
        public static let waitsForKey = "組織の鍵の署名待ち"
        public static let askingOnMac = "Mac で確認してください"

        public static let seatsHeading = "まだ参加していない人"
        public static let noSeats = "まだ参加していない人はいません。"

        public static let makeLink = "招待リンクを作成する"
        public static let linkEmail = "メールアドレス"
        public static let linkCopy = "コピー"
        public static let linkClose = "閉じる"
        public static let linkLocalOnly = "このリンクは、ノードのあるマシンでだけ開けます。"
        public static let linkFailed = "作成できませんでした。"

        /// The words of the node's refusal of an address, by its code; a code with no words of its own says that no link was made.
        public static func linkRefused(code: String) -> String {
            switch code {
            case "claimEmailIsOwner": "そのアドレスは、ノードの管理者のアドレスです。"
            case "claimEmailIsGuest": "そのアドレスは、すでにゲストとして登録されています。"
            case "invalid": "メールアドレスの形ではありません。"
            default: linkFailed
            }
        }
    }
}
