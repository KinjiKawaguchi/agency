import Foundation

extension Ja {
    /// The 「プラグインの設定」 part of a plugin's settings sheet, as the owner's mock words it (agency#3778): the plugin's own settings, why a value typed is not taken, and what the sheet says
    /// when the plugin changed them.
    public enum PluginSettings {
        public static let title = "プラグインの設定"
        /// The placeholder of a field nothing is typed in, and what stands under it when the plugin has a value of its own for it.
        public static let none = Ja.Plugins.noLimit
        public static func standing(_ value: String) -> String { "既定 \(value)" }
        public static func lineCount(_ count: Int) -> String { "\(count) 行" }
        /// Said of a setting's lines: one value on each.
        public static let linesHint = "1 行に 1 つ"

        /// At the top of the sheet, when the node cannot read the plugin as it is attached.
        public static let changed = "プラグインの項目が変わったため、この付け方では読めません。設定を見直して保存すると、また読みます。"

        public static func problem(_ problem: SettingField.Problem) -> String {
            switch problem {
            case .tooLong: "長すぎます（\(SettingField.maxCharacters) 文字までです）。"
            case .notOneLine: "1 行で入れてください。"
            case .hidden: "表示されない文字が入っています。"
            case .notWhole: "整数（\(SettingField.maxDigits) 桁まで）で入れてください。"
            case .notAURL: "https で始まる、ホスト名のある URL を入れてください。"
            case .tooManyLines: "行が多すぎます（\(SettingField.maxLines) 行までです）。"
            case .notAChoice: "選べるものの中から選んでください。"
            }
        }
    }
}
