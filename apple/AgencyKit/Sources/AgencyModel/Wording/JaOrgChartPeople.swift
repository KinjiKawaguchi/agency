import Foundation

extension Ja.OrgChart {
    /// The words of the chart of people and agents in units. A unit has no name of its own in Japanese: its area shows its label, and what it
    /// holds. The head is named by the glossary's words: 部長 of a unit, リーダー of a team, 組織の長 of the org.
    public enum People {
        public static let orgHead = "組織の長"
        public static let unitHead = "部長"
        public static let teamHead = "リーダー"
        public static let orgMember = "組織のメンバー"
        public static let agent = "AI エージェント"
        public static let noUnit = "所属なし"
        public static let noHead = "責任者はいません"
        public static let notDrawn = "このノードは、組織図をまだ返しません。"
        public static let hasNoNodes = "この組織には、まだ誰もいません。"

        public static func alsoHeads(_ count: Int) -> String { "\(count) つを兼務" }
        public static func reportsTo(_ label: String) -> String { "報告先: \(label)" }
        public static func holds(people: Int, agents: Int) -> String { "組織のメンバー \(people) 人、AI エージェント \(agents) 体" }
        public static func waiting(_ count: Int) -> String { "待っているリクエスト \(count) 件" }
        public static func runtimeLead(_ name: String) -> String { "チームのランタイムは、\(name) をリーダーとしています" }
        public static func fold(_ label: String) -> String { "\(label) をたたむ" }
        public static func unfold(_ label: String) -> String { "\(label) を開く" }
    }
}
