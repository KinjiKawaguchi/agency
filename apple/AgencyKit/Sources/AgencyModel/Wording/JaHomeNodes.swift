import Foundation

extension Ja {
    /// The home nodes this device knows, and the way to switch between them (agency#117).
    public enum HomeNodes {
        public static let title = "ホームノード"
        public static let switchHeading = "ホームノードを切り替える"
        public static let current = "いま使っているホームノード"
        public static let others = "ほかのホームノード"
        public static let none = "ほかのホームノードはありません。"
        public static let configured = "このノードの設定にあります"
        public static let add = "ホームノードを追加"
        public static let addressField = "アドレス"
        public static let labelField = "名前（なくてもかまいません）"
        public static let addConfirm = "追加する"
        public static let forget = "このアプリから忘れる"
        public static let forgetConfirm = "忘れる"
        public static func forgetExplain(_ host: String) -> String {
            "\(host) のサインインと、このアプリの鍵と、書きかけの下書きと、通知の選びを、このアプリから消します。このホームノードに登録した通知は、先に止めます。ホームノードの署名に使うブラウザとアプリの一覧には、このアプリが残ります。もう一度使うには、サインインとこのアプリの登録が必要です。"
        }
        public static let stopFailedTitle = "通知を止められませんでした"
        public static func stopFailed(_ host: String) -> String {
            "\(host) に、このアプリへの通知を止めるよう伝えられませんでした。このまま進むと、ホームノードの署名に使うブラウザとアプリの一覧でこのアプリの登録を解除するまで、通知が届き続けることがあります。"
        }
        public static let forgetAnyway = "それでも忘れる"
        public static let forgetDiscardConfirm = "決定を破棄して忘れる"
        public static let forgetAnywayDiscard = "決定を破棄して、それでも忘れる"
        public static let forgetDiscardMessagesConfirm = "メッセージを破棄して忘れる"
        public static let forgetAnywayDiscardMessages = "メッセージを破棄して、それでも忘れる"
        public static let forgetDiscardAllConfirm = "破棄して忘れる"
        public static let forgetAnywayDiscardAll = "破棄して、それでも忘れる"

        /// What forgetting does to the decisions kept for the node, in the words of the Android confirmation (agency#1492) with this app's name for the act, 忘れる.
        /// It says what the node has not confirmed, never that a decision did not arrive, and that decisions the node already has cannot be recalled.
        public static func forgetKeptDecisions(_ kept: KeptCount, host: String) -> String? {
            switch kept {
            case .none: nil
            case .waiting(let count):
                "ホームノードが受け取ったことを確認できていない決定が \(JaFormat.integer(count)) 件あります。\(host) を忘れると、このアプリに残した決定を破棄し、これ以上送りません。ホームノードがすでに受け取った決定は、取り消せません。"
            case .unreadable:
                "このアプリに残した決定の数を確認できませんでした。\(host) を忘れると、残した決定を破棄し、これ以上送りません。ホームノードがすでに受け取った決定は、取り消せません。"
            }
        }

        /// What forgetting does to the messages to agents kept for the node. The same as for decisions, without the sentence about what the node already has: nothing on the
        /// node's side says that a message it took cannot be recalled, so nothing is claimed of one it took.
        public static func forgetKeptMessages(_ kept: KeptCount, host: String) -> String? {
            switch kept {
            case .none: nil
            case .waiting(let count):
                "エージェントへのメッセージが \(JaFormat.integer(count)) 件、ホームノードが受け取ったことを確認できていません。\(host) を忘れると、このアプリに残したメッセージを破棄し、これ以上送りません。"
            case .unreadable:
                "このアプリに残したエージェントへのメッセージの数を確認できませんでした。\(host) を忘れると、残したメッセージを破棄し、これ以上送りません。"
            }
        }

        /// What is said of what is kept: the decisions, then the messages, a blank line between them.
        public static func forgetKept(_ kept: KeptForForget, host: String) -> String? {
            let sentences = [forgetKeptDecisions(kept.decisions, host: host), forgetKeptMessages(kept.messages, host: host)].compactMap { $0 }
            return sentences.isEmpty ? nil : sentences.joined(separator: "\n\n")
        }

        /// The message of the confirmation: what is said of what is kept first, then what else goes.
        public static func forgetMessage(_ host: String, kept: KeptForForget) -> String {
            [forgetKept(kept, host: host), forgetExplain(host)].compactMap { $0 }.joined(separator: "\n\n")
        }

        /// The message when the node could not be told to stop its notifications.
        public static func stopFailedMessage(_ host: String, kept: KeptForForget) -> String {
            [forgetKept(kept, host: host), stopFailed(host)].compactMap { $0 }.joined(separator: "\n\n")
        }

        /// The button that forgets: it says what it discards, the decisions, the messages, or both.
        public static func forgetConfirm(kept: KeptForForget) -> String {
            switch (kept.decisions.isToWarn, kept.messages.isToWarn) {
            case (false, false): forgetConfirm
            case (true, false): forgetDiscardConfirm
            case (false, true): forgetDiscardMessagesConfirm
            case (true, true): forgetDiscardAllConfirm
            }
        }

        /// The button of the alert for a node that could not be told to stop.
        public static func forgetAnyway(kept: KeptForForget) -> String {
            switch (kept.decisions.isToWarn, kept.messages.isToWarn) {
            case (false, false): forgetAnyway
            case (true, false): forgetAnywayDiscard
            case (false, true): forgetAnywayDiscardMessages
            case (true, true): forgetAnywayDiscardAll
            }
        }
        public static let leaveConfirm = "出る"
        /// What leaving the node that is open does: the sign-in goes from this app and the node's notifications are stopped first; the key, the drafts and the node's place on the list stay.
        public static func leaveMessage(_ host: String) -> String {
            "\(host) のサインインを、このアプリから消します。このホームノードに登録した通知は、先に止めます。このアプリの鍵と書きかけの下書きは残り、このホームノードは一覧に残ります。もう一度使うには、サインインが必要です。"
        }
        public static let leaveAnyway = "それでも出る"
        public static let cancel = "やめる"
        public static let notificationNotOpened = "通知を開けません"
        /// A tapped notification of a home node this device does not have; the org it is about, when it names one.
        public static func notificationOfAnotherNode(org: String?) -> String {
            org.map { "この通知（組織: \($0)）は、このアプリにないホームノードのものです。" } ?? "この通知は、このアプリにないホームノードのものです。"
        }
        public static let working = "ホームノードに伝えています"
        public static let switchHint = "切り替えると、このホームノードのサインインと鍵はそのまま残ります。"
        public static let signInTitle = "サインインが必要です"
    }
}
