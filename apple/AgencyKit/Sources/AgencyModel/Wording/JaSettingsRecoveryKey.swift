import AgencyAPI
import Foundation

extension Ja.Settings {
    /// The recovery key row: the owner's words, the same as the web's (`settingsScreen.values.key…` and `settingsScreen.recoveryKey` of `i18n/ja/settingsScreen.ts`).
    public enum RecoveryKey {
        /// The value at the right of the row.
        public static func value(_ state: RecoveryKeyState.State) -> String {
            switch state {
            case .made: "あります"
            case .notMade: "まだありません"
            case .notKnown: "分かりません"
            }
        }

        public static func made(_ org: String) -> String { "\(org) のリカバリーキーがあります。" }
        public static func madeOn(_ org: String, _ day: String) -> String { "\(org) のリカバリーキーがあります。\(day) に作りました。" }
        public static func notMade(_ org: String) -> String { "\(org) のリカバリーキーはまだありません。" }
        public static func notKnown(_ org: String) -> String { "このノードは、\(org) のリカバリーキーがあるかどうかを答えませんでした。" }
        public static let toMake = "作るには、組織の鍵のノードで、次を実行します。"
        public static let toReplace = "取り替えるには、組織の鍵のノードで、次を実行します。"
        public static let words = "24 語のリカバリーフレーズは、コマンドを実行した画面にだけ出ます。ここには出しません。"

        /// What the node says of one org's key, as a sentence: when it was made, when the node said.
        public static func sentence(for key: OrgRecoveryKey) -> String {
            switch key.state {
            case .made: key.madeAt.map { madeOn(key.orgLabel, JaFormat.dayWithYear($0)) } ?? made(key.orgLabel)
            case .notMade: notMade(key.orgLabel)
            case .notKnown: notKnown(key.orgLabel)
            }
        }
    }
}
