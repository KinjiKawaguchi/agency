import Foundation

extension Ja {
    /// What the screens say of the key and how it is confirmed.
    public enum Key {
        /// What the person confirms with, as the start of "…確認します" ("Face ID で", "Touch ID か Mac のパスワードで"); a Latin-script name takes a space before the particle, katakana does not.
        /// The name is the device's own: a Touch ID phone never says Face ID.
        static func by(_ protection: KeyProtection) -> String {
            switch protection {
            case .faceID: "Face ID で"
            case .touchID: "Touch ID で"
            case .faceIDOrPasscode: "Face ID かパスコードで"
            case .touchIDOrPasscode: "Touch ID かパスコードで"
            case .passcode: "パスコードで"
            case .touchIDOrPassword: "Touch ID か Mac のパスワードで"
            }
        }

        /// The symbol for the confirmation.
        public static func symbol(_ protection: KeyProtection) -> String {
            switch protection {
            case .faceID, .faceIDOrPasscode: "faceid"
            case .touchID, .touchIDOrPasscode, .touchIDOrPassword: "touchid"
            case .passcode: "lock"
            }
        }

        public static func confirmSend(_ protection: KeyProtection) -> String { "送るときに \(by(protection))確認します。" }

        public static func confirmAdd(_ protection: KeyProtection) -> String { "追加するときに \(by(protection))確認します。" }

        public static func resetExplain(_ protection: KeyProtection) -> String {
            switch protection {
            case .faceID:
                "Face ID の登録を変えたあとで署名できなくなったときに使います。作り直すと、このアプリをもう一度追加する必要があります。"
            case .touchID:
                "Touch ID の登録を変えたあとで署名できなくなったときに使います。作り直すと、このアプリをもう一度追加する必要があります。"
            case .faceIDOrPasscode, .touchIDOrPasscode, .passcode:
                "鍵を使えなくなったときに使います。作り直すと、このアプリをもう一度追加する必要があります。"
            case .touchIDOrPassword:
                "鍵を使えなくなったときに使います。作り直すと、この Mac をもう一度追加する必要があります。"
            }
        }

        /// The screen for a key that is stored and cannot be used now.
        public enum Unusable {
            public static let title = "このアプリの鍵を使えません"
            public static let explain = "決定に署名する鍵はこのアプリに残っていますが、いまは使えません。画面がロックされている、生体認証の登録を変えた、などが考えられます。鍵は自動では作り直しません。"
            public static func reason(_ text: String) -> String { "理由: \(text)" }
            public static let tryAgain = "もう一度試す"
            /// What a decision that cannot be signed says while the key cannot be used.
            public static let cannotDecide = "このアプリの鍵を使えないため、決定はできません。読むことはできます。もう一度試すか、鍵を作り直してください。"
            /// Said when the Keychain would not delete the key the person chose to make again: it is still there.
            public static func resetFailed(_ reason: String) -> String { "鍵を作り直せませんでした。いまの鍵はそのまま残っています: \(reason)" }
            public static let makeExplain = "使えない鍵は残したまま、新しい鍵を作って、このアプリをもう一度追加します。追加するまで、このアプリでは決定も、コメントもできません。"
        }

        /// The screen for a key that was in use and is gone from this device: with the passcode, or because the app was restored to another phone or a Mac was migrated.
        /// It is not made again by itself, since a new key is a new device to the node and the old one stays listed.
        public enum Gone {
            public static let title = "このアプリの鍵がなくなりました"
            public static func explain(previousCode: String) -> String {
                "決定に署名する鍵が、このアプリから消えています。パスコードを消した、または別の iPhone、iPad、Mac に復元した、などが考えられます。鍵は自動では作りません。ノードには、前の鍵（照合コード \(previousCode)）が、追加されたブラウザやアプリとして残っています。その鍵は、もう署名できません。"
            }
            public static let make = "新しい鍵を作る"
            public static let makeExplain = "新しい鍵を作って、このアプリをもう一度追加します。追加したあと、ほかのブラウザやアプリの一覧から、前の鍵を外してください。追加するまで、このアプリでは決定も、コメントもできません。"
            /// What a decision that cannot be signed says while the key is gone.
            public static let cannotDecide = "このアプリの鍵がなくなったため、決定はできません。読むことはできます。新しい鍵を作ってください。"
        }

        public static func noKey(_ protection: KeyProtection) -> String {
            switch protection {
            case .faceID: "このアプリでは、決定に署名する鍵を作れません。Face ID を設定してから、アプリを開き直してください。"
            case .touchID: "このアプリでは、決定に署名する鍵を作れません。Touch ID を設定してから、アプリを開き直してください。"
            case .faceIDOrPasscode, .touchIDOrPasscode, .passcode: "このアプリでは、決定に署名する鍵を作れません。パスコードを設定してから、アプリを開き直してください。"
            case .touchIDOrPassword: "この Mac では、決定に署名する鍵を作れません。Touch ID かパスワードを使える状態にしてから、アプリを開き直してください。"
            }
        }
    }
}
