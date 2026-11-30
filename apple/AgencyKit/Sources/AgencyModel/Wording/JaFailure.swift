import Foundation

extension Ja {
    /// The reasons a failure gives, which the screens show inside their own sentences (「読み込めませんでした: <理由>」, 「送れませんでした: <理由>」, 「理由: <理由>」).
    /// The node's own messages are shown as the node wrote them; these are the ones the app writes.
    public enum Failure {
        public static let notSignedIn = "サインインしていません。"
        public static let unreadable = "ノードの答えを読み取れませんでした。"

        /// Why a reply could not be made, for a reply the controls of the screen should not have let through.
        public static func reply(_ error: DeskReplyError) -> String {
            switch error {
            case .notYours: "これは、あなた宛てのリクエストではありません。"
            case .unknownOption: "この選択肢は選べません。"
            case .optionsNeedAChoiceOrAComment: "選択肢を選ぶか、コメントを書いてください。"
            case .textRequired: "文章を入力してください。"
            case .noOptionsToChoose: "このリクエストには選択肢がありません。文章で答えてください。"
            case .cannotAnswerHere: Ja.Paper.cannotAnswerHere
            }
        }

        /// This phone's key could not be made.
        public static let noSecureEnclave = "この端末には Secure Enclave がありません。"
        public static func keyProtectionNotSet(_ reason: String) -> String { "鍵の保護を設定できませんでした: \(reason)" }
        /// When the system gave no reason.
        public static let unknownReason = "理由は分かりません"
    }
}
