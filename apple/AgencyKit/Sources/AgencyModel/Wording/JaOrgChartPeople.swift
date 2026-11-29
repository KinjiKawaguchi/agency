import Foundation

extension Ja.OrgChart {
    /// The words of the chart of people and agents in units, the web's (`web/src/i18n/ja/chart.ts`). A unit has no name of its own in Japanese:
    /// its area says 部署 or チーム by whether a team runs it, and shows its label. The head is named by where it is drawn: 部長 of a unit,
    /// リーダー of a team, 組織の長 of the org.
    public enum People {
        public static let orgHead = "組織の長"
        public static let unitHead = "部長"
        public static let teamHead = "リーダー"
        public static let orgMember = "組織のメンバー"
        public static let agent = "AI エージェント"
        public static let noHead = "責任者はいません"
        public static let empty = "この図には、まだだれもいません。"
        public static let foldAll = "すべて畳む"
        public static let unfoldAll = "すべて開く"

        public static func alsoHeads(_ count: Int) -> String { "\(count) つを兼務" }
        public static func reportsTo(_ label: String) -> String { "報告先: \(label)" }
        public static func sitsIn(_ unit: String) -> String { "所属: \(unit)" }
        public static func head(_ role: String, _ label: String) -> String { "\(role): \(label)" }
        public static func holds(people: Int, agents: Int) -> String { "組織のメンバー \(people) 人、AI エージェント \(agents) 体" }
        public static func waiting(_ count: Int) -> String { "\(count) 件のリクエストが待っています" }
        public static func runtimeLead(_ name: String) -> String { "チームのランタイムは、\(name) をリーダーとしています" }
        public static func fold(_ label: String) -> String { "\(label) を畳む" }
        public static func unfold(_ label: String) -> String { "\(label) を開く" }
    }
}
