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

        public static func confirmAdd(_ protection: KeyProtection) -> String { "登録するときに \(by(protection))確認します。" }

        public static func resetExplain(_ protection: KeyProtection) -> String {
            switch protection {
            case .faceID:
                "Face ID の登録を変えたあとで署名できなくなったときに使います。作り直すと、このアプリをもう一度登録する必要があります。"
            case .touchID:
                "Touch ID の登録を変えたあとで署名できなくなったときに使います。作り直すと、このアプリをもう一度登録する必要があります。"
            case .faceIDOrPasscode, .touchIDOrPasscode, .passcode:
                "鍵を使えなくなったときに使います。作り直すと、このアプリをもう一度登録する必要があります。"
            case .touchIDOrPassword:
                "鍵を使えなくなったときに使います。作り直すと、この Mac をもう一度登録する必要があります。"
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
            public static let makeExplain = "使えない鍵は残したまま、新しい鍵を作って、このアプリをもう一度登録します。登録するまで、このアプリでは決定も、コメントもできません。"
        }

        /// The screen for a key that was in use and is gone from this device: with the passcode, or because the app was restored to another phone or a Mac was migrated.
        /// It is not made again by itself, since a new key is a new device to the node and the old one stays listed.
        public enum Gone {
            public static let title = "このアプリの鍵がなくなりました"
            public static func explain(previousCode: String) -> String {
                "決定に署名する鍵が、このアプリから消えています。パスコードを消した、または別の iPhone、iPad、Mac に復元した、などが考えられます。鍵は自動では作りません。ノードには、前の鍵（照合コード \(previousCode)）が、登録されたブラウザやアプリとして残っています。その鍵は、もう署名できません。"
            }
            public static let make = "新しい鍵を作る"
            public static let makeExplain = "新しい鍵を作って、このアプリをもう一度登録します。登録したあと、ほかのブラウザやアプリの一覧で、前の鍵の登録を解除してください。登録するまで、このアプリでは決定も、コメントもできません。"
            /// What a decision that cannot be signed says while the key is gone.
            public static let cannotDecide = "このアプリの鍵がなくなったため、決定はできません。読むことはできます。新しい鍵を作ってください。"
        }

        /// Moving a key made to take Face ID alone to one that takes Face ID or the passcode (`KeyMover`).
        public enum Move {
            public static let title = "鍵を、パスコードでも使える形に移す"
            public static let explain = "いまの鍵は、Face ID だけで使う形です。Face ID かパスコードで使える新しい鍵を作り、いまの鍵でそれを登録してから、いまの鍵の登録を解除します。途中で、いまの鍵の確認が出ます。ノードに受け取られるまで、いまの鍵を使い続けます。"
            public static let button = "鍵を移す"
            public static let confirm = "移す"
            public static let moving = "移しています…"
            public static let otherKeyKept = "別の鍵がすでに保存されているため、移せません。アプリを開き直してください。"
            public static let noRequest = "新しい鍵の登録の申し込みが、ノードの一覧に見当たりません"
            public static let moved = "鍵を移しました。この鍵は、Face ID かパスコードで使えます。"
            public static func earlierKept(_ reason: String) -> String {
                "新しい鍵に移しましたが、前の鍵の登録を解除できませんでした: \(reason)。前の鍵は一覧に残っています。一覧で登録を解除してください。"
            }
            public static let additionNotTaken = "新しい鍵の登録が、まだノードに受け取られていません。ルートの確認を待っているときは、確認してから、もう一度「鍵を移す」を押してください。それまでは、いまの鍵を使います。"
            /// Said after the earlier key could not sign: the new key's code, and the two ways to add it without the earlier key.
            public static func fromAnother(_ code: String) -> String {
                "新しい鍵の照合コードは \(code) です。登録済みの別のブラウザやアプリでこのコードを確かめて登録するか、ノードのマシンで「agency device-add」を実行すると、いまの鍵を使わずに登録できます。登録できたら、もう一度「鍵を移す」を押してください。"
            }
            public static let decisionsKept = "送信待ちの決定が残っているため、まだ移せません。先に送り終えてください。"
            public static let removalNotTaken = "前の鍵の登録を解除する操作が、まだノードの一覧に反映されていません。ルートの確認を待っているときは、確認してから、もう一度「鍵を移す」を押してください。それまで、前の鍵は消さずに残します。"
            public static let orgNotRead = "ノードの一覧に、前の鍵がある組織の一部が出てきませんでした。もう一度「鍵を移す」を押してください。それまで、前の鍵は消さずに残します。"
            /// What the person is told of how the move came out.
            public static func said(_ outcome: KeyMoveOutcome) -> String {
                switch outcome {
                case .moved: moved
                case .movedEarlierKept(let reason): earlierKept(reason)
                case .additionNotTaken: additionNotTaken
                }
            }

            public static func cannotMake(_ reason: String) -> String { "新しい鍵を作れませんでした。いまの鍵はそのまま使えます: \(reason)" }
            public static func failed(_ reason: String) -> String {
                "鍵を移せませんでした。いまの鍵はそのまま使えます: \(reason)。もう一度「鍵を移す」を押すと、続きから進みます。"
            }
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
