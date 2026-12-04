import Foundation

/// How this device's key asks the person to confirm each signature: the iPhone and iPad with Face ID or the device passcode, the Mac with
/// Touch ID or the account's password (the key is the Secure Enclave's on all of them; none has a rule that needs a biometric, because a
/// device may have none, or be used closed, and a biometric that is locked out has to have another way). `faceID` is a key that was made to
/// take Face ID alone, and that stays in use until the person moves it.
public enum KeyProtection: Sendable {
    case faceID
    case faceIDOrPasscode
    case touchIDOrPassword
}

extension Ja {
    /// What the screens say of the key and how it is confirmed.
    public enum Key {
        /// What the person confirms with, as the start of "…確認します" ("Face ID で", "Touch ID か Mac のパスワードで"); a Latin-script name takes a space before the particle, katakana does not.
        static func by(_ protection: KeyProtection) -> String {
            switch protection {
            case .faceID: "Face ID で"
            case .faceIDOrPasscode: "Face ID かパスコードで"
            case .touchIDOrPassword: "Touch ID か Mac のパスワードで"
            }
        }

        /// The symbol for the confirmation.
        public static func symbol(_ protection: KeyProtection) -> String {
            switch protection {
            case .faceID, .faceIDOrPasscode: "faceid"
            case .touchIDOrPassword: "touchid"
            }
        }

        public static func confirmSend(_ protection: KeyProtection) -> String { "送るときに \(by(protection))確認します。" }

        public static func confirmAdd(_ protection: KeyProtection) -> String { "追加するときに \(by(protection))確認します。" }

        public static func resetExplain(_ protection: KeyProtection) -> String {
            switch protection {
            case .faceID:
                "Face ID の登録を変えたあとで署名できなくなったときに使います。作り直すと、このアプリをもう一度追加する必要があります。"
            case .faceIDOrPasscode:
                "鍵を使えなくなったときに使います。作り直すと、このアプリをもう一度追加する必要があります。"
            case .touchIDOrPassword:
                "鍵を使えなくなったときに使います。作り直すと、この Mac をもう一度追加する必要があります。"
            }
        }

        /// The screen for a key that is stored and cannot be used now.
        public enum Unusable {
            public static let title = "このアプリの鍵を使えません"
            public static let explain = "決定に署名する鍵はこのアプリに残っていますが、いまは使えません。画面がロックされている、Face ID の登録を変えた、パスコードを消した、などが考えられます。鍵は自動では作り直しません。"
            public static func reason(_ text: String) -> String { "理由: \(text)" }
            public static let tryAgain = "もう一度試す"
            /// What a decision that cannot be signed says while the key cannot be used.
            public static let cannotDecide = "このアプリの鍵を使えないため、決定はできません。読むことはできます。もう一度試すか、鍵を作り直してください。"
            /// Said when the Keychain would not delete the key the person chose to make again: it is still there.
            public static func resetFailed(_ reason: String) -> String { "鍵を作り直せませんでした。いまの鍵はそのまま残っています: \(reason)" }
            public static let makeExplain = "使えない鍵は残したまま、新しい鍵を作って、このアプリをもう一度追加します。追加するまで、このアプリでは決定も、コメントもできません。"
        }

        public static func noKey(_ protection: KeyProtection) -> String {
            switch protection {
            case .faceID: "このアプリでは、決定に署名する鍵を作れません。Face ID を設定してから、アプリを開き直してください。"
            case .faceIDOrPasscode: "このアプリでは、決定に署名する鍵を作れません。パスコードを設定してから、アプリを開き直してください。"
            case .touchIDOrPassword: "この Mac では、決定に署名する鍵を作れません。Touch ID かパスワードを使える状態にしてから、アプリを開き直してください。"
            }
        }
    }
}
