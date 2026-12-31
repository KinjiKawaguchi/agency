import Foundation

extension Ja.Settings {
    /// The screen of the row プラグイン: what the node can run, the ones that are on, then the ones that can be turned on. The plugins' names and what they read are the node's words.
    public enum Plugins {
        public static func on(_ count: Int) -> String { "入れてある \(count) つ" }

        public static let onHeading = "入れてあるもの"
        public static let availableHeading = "入れられるもの"
        public static let noneOn = "ありません。"
        public static let attachedTo = "付いているチーム: "
        public static let keys = "使う鍵: "
        public static let keysUnreadable = "使う鍵を読めませんでした"
        public static let separator = "、"
        public static func key(_ name: String, isSet: Bool) -> String { "\(name)（\(isSet ? "設定済み" : "未設定")）" }

        public static let turnOn = "入れる"
        public static let turnOff = "外す"
        public static let turningOn = "入れています"
        public static let turningOff = "外しています"
        public static func turnOnLabel(_ name: String) -> String { "\(name)を入れる" }
        public static func turnOffLabel(_ name: String) -> String { "\(name)を外す" }
        public static let attachHint = "プラグインをチームに付けるのは、組織の画面のチームの「状態」からです。"
        public static let unreadable = "読み込めません。"

        /// What a switch that failed says, by kind: never the node's own words.
        public static func switchFailed(_ failure: PluginSwitchFailure) -> String {
            switch failure {
            case .refused: "切り替えられませんでした。ノードが受け付けませんでした。"
            case .unreachable: "切り替えられませんでした。ノードに接続できません。"
            case .couldNotAnswer: "切り替えられませんでした。ノードがいま、答えを返せませんでした。"
            }
        }
    }
}
