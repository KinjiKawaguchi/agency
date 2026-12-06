import AgencyAPI
import Foundation

extension Ja {
    /// The participants and work screen, from the web client's Japanese (`people` in `ja/people.ts`).
    public enum People {
        public static let title = "メンバーの作業状況"
        public static let holding = "担当"
        public static let unassigned = "担当なし"
        public static let noTeams = "まだチームがありません。"

        public static func team(_ label: String) -> String { "\(label) チーム" }
        public static func summary(working: Int, of total: Int) -> String { "メンバー \(total) 人のうち \(working) 人が作業中です。" }
        public static func waitingOnYou(_ count: Int) -> String { "メンバー \(count) 人があなたの返事を待っています。" }
        public static func since(_ when: String) -> String { "\(when) から" }


    }
}
