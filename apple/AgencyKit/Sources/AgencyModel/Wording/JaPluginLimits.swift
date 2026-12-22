import Foundation

extension Ja {
    /// The 「守る決まり」 part of a plugin's settings sheet, as the owner's mock words it (agency#3778): what a rule measures and which side keeps it, the field of its limit, and why a figure
    /// typed is not taken.
    public enum PluginLimits {
        public static let title = "守る決まり"
        /// Under a rule's name: what it measures, and which side of the limit keeps it.
        public static func caption(measure: RuleLimitField.Measure, kind: RuleLimitField.Kind) -> String {
            "\(measureName(measure)) · \(kind == .atMost ? "以下なら守れています" : "以上なら守れています")"
        }

        private static func measureName(_ measure: RuleLimitField.Measure) -> String {
            switch measure {
            case .count: "件数"
            case .percent: "割合"
            case .seconds: "時間"
            case .ratio: "比"
            }
        }

        /// What stands beside the field, the unit of the figure typed.
        public static func suffix(of measure: RuleLimitField.Measure) -> String? {
            switch measure {
            case .count: "件"
            case .percent: "%"
            case .seconds, .ratio: nil
            }
        }

        public static func unit(_ unit: LimitEntry.Unit) -> String {
            switch unit {
            case .second: "秒"
            case .minute: Ja.Plugins.minute
            case .hour: Ja.Plugins.hour
            case .day: Ja.Plugins.day
            }
        }

        /// The placeholder of a field with no limit, and the hint under it that says which limit the plugin keeps to then.
        public static let none = Ja.Plugins.noLimit
        public static func standing(_ figure: String) -> String { "既定 \(figure)" }
        /// Said of the menu beside a duration: the unit it is typed in.
        public static let durationLabel = "単位"
        public static let decide = "決まりを決める"
        public static let remove = "決まりを外す"
        public static let note = "空にすると決まりを外します（既定のある決まりは既定に戻ります）。"

        public static func problem(_ problem: LimitEntry.Problem) -> String {
            switch problem {
            case .notANumber: "0 以上の数を入れてください。"
            case .notWhole: "件数は整数で入れてください。"
            case .outOfRange: "大きすぎるか、小数点以下が長すぎます。"
            }
        }
    }
}
