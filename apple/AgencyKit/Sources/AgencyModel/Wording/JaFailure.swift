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
        public static let noSuchConversation = "このチャットはありません。"

        /// The key of this device is locked with Face ID or Touch ID, which the system has locked after attempts that did not match: the passcode of the device turns it back on.
        /// `biometry` is "Face ID" or "Touch ID", `device` is "iPhone" or "iPad".
        /// `retry` is what the person does after it: send the message again, or try the change again.
        public static func biometryLocked(biometry: String, device: String, retry: SigningRetry = .send) -> String {
            "\(biometry) が使えなくなっています。\(device) のパスコードを入力して使えるようにしてから、\(retry.words)"
        }
        /// A change of devices that went to several orgs: one or more of them could not be signed for after an earlier one had answered, so "nothing was sent" would be untrue.
        /// A second try is safe: it is made again from the list the node gives, and an org that has the change is not sent it again.
        public static let couldNotSignSome = "署名できなかった組織があります。先に答えた組織の結果は、そのまま残してあります。もう一度試してください。"
        /// The device key did not sign and the system's reason is not one the app has words for.
        public static let couldNotSign = "署名できませんでした。何も送っていません。もう一度試してください。"

        /// This phone's key could not be made.
        public static let noSecureEnclave = "この機種には Secure Enclave がありません。"
        public static func keyProtectionNotSet(_ reason: String) -> String { "鍵の保護を設定できませんでした: \(reason)" }
        /// When the system gave no reason.
        public static let unknownReason = "理由は分かりません"

        /// What a write that failed says of what happened, by what the node answered: the web's words (`app.unreachable` and the `write…` words of `i18n/ja/shell.ts`).
        public enum Write {
            public static let unreachable = "ノードに接続できません。少し待って、もう一度試してください。"
            public static let couldNotAnswer = "ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。"
            public static let forbidden = "このノードでは、この操作は許されていません。"
            public static let gone = "対象は、もうありません。開き直して、確かめてください。"
            public static let tooLarge = "大きすぎて、ノードが受け取れません。小さくしてください。"
            public static let busy = "ノードが、受け付ける速さを抑えています。少し待って、もう一度試してください。"
            public static let notAccepted = "ノードが受け付けませんでした。"
            public static func refused(_ reason: String) -> String { "ノードが受け付けませんでした: 「\(reason)」" }
        }
    }
}
