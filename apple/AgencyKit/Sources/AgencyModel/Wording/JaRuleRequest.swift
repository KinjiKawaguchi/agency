import Foundation

extension Ja {
    /// The request the node files when a plugin's rule is broken, as the owner's mock draws it (agency#3778, form B): the mark, who it is from, since when, and the link to the unit's page.
    public enum RuleRequest {
        public static let mark = "決まり"
        public static let drafter = "決まり（ノード）"
        public static func title(unit: String, plugin: String) -> String { "\(unit) が「\(plugin)」の決まりを守れていません" }
        public static func since(_ time: String) -> String { "\(drafter) · \(time) から" }
        public static let seeUnit = "チームのページで見る"
        public static let note = "どの決まりかと数字は、このチームのプラグインのパネルにあります。守れるようになると、このリクエストは自然に閉じます。"
    }
}
