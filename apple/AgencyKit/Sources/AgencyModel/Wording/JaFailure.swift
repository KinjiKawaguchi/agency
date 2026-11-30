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

        /// A key was stored for this device, and the Keychain then had none: shown as the reason on the card of a key that cannot be used.
        public static let keyWentMissing = "このアプリの署名の鍵が、見つかりませんでした。"
        /// What the Keychain's error says when the system gives no message for it (its status follows).
        public static let keychainError = "キーチェーンのエラー"
        /// A conversation that the app never asked the node for: its key is not one the node could have given.
        public static let noSuchConversation = "この会話はありません。"

        /// This phone's key could not be made.
        public static let noSecureEnclave = "この機種には Secure Enclave がありません。"
        public static func keyProtectionNotSet(_ reason: String) -> String { "鍵の保護を設定できませんでした: \(reason)" }
        /// When the system gave no reason.
        public static let unknownReason = "理由は分かりません"
    }
}
