import Foundation

extension Ja {
    /// Conversations with agents (#808): what the screens say. The names are the glossary's: 会話, メッセージ, 返信, 話しかける. The reason of a failure is shown as the
    /// node or the network gave it, never reworded.
    public enum Talk {
        /// What Face ID says it is for.
        public static func faceIDReason(agent: String) -> String { "\(agent)へのメッセージに署名します。" }

        public static let title = "話しかけられる AI エージェント"
        public static let menu = "会話"
        public static let talkTo = "話しかける"
        public static let gone = "この AI エージェントとの会話は、いまは開けません。"
        public static func talkToAgent(_ label: String) -> String { "\(label)に話しかける" }
        public static let unavailable = "このノードは AI エージェントとの会話に対応していません。"
        public static let empty = "メッセージを受け取る AI エージェントはまだありません。チームの設定で、メッセージを受け取れるようにしてください。"
        public static let teamsMissing = "次のチームは読み取れなかったため、その AI エージェントは一覧にありません:"
        public static let awaitingReply = "返信待ち"
        public static let noConversation = "まだ何も書かれていません"
        public static func team(_ label: String) -> String { "チーム \(label)" }

        /// What the team's runtime says the agent is doing; `nil` for no state, which is never drawn as idle.
        public static func state(_ state: String?) -> String? {
            switch state {
            case "working": "作業中"
            case "idle": "待機中"
            case "away": "起動していません"
            default: nil
            }
        }

        public static func conversationWith(_ label: String) -> String { "\(label)との会話" }
        public static let reading = "会話を読み取っています…"
        public static let nothingWritten = "まだ何も書かれていません。"
        public static let away = "セッションが起動していません。メッセージは起動するまで待ちますが、長引くと期限が切れます。"
        public static let held = "この返信は保留されました。秘密が含まれているように見えたためです。"
        public static let noReplyYet = "返信はまだありません"
        public static let readFailed = "会話を今は読み取れませんでした。表示しているのは最後に読み取れた内容です。"

        /// Where a message the node took is, in the glossary's words: the node's state, never the client's leg.
        public enum Message {
            public static func queued(_ agent: String) -> String { "\(agent)に届けています" }
            public static func delivered(_ agent: String) -> String { "\(agent)に届きました" }
            public static let expired = "届きませんでした(期限切れ)"
            public static func refused(_ reason: String?) -> String {
                reason.map { "届きませんでした: \($0)" } ?? "届きませんでした(受け付けられませんでした)"
            }
            public static let unknown = "今どこにあるか分かりません"
        }

        /// A message the node has not taken yet, kept on the device: the client's leg to its node.
        public enum Kept {
            public static let sending = "送信中…"
            public static func retrying(nextInSeconds seconds: Int) -> String {
                if seconds <= 1 { return "まだ送れていません。まもなく再送します。" }
                return "まだ送れていません。次の再送は " + (seconds < 60 ? "1 分以内" : "\((seconds + 30) / 60) 分後") + " です。"
            }
            public static func failed(_ reason: String) -> String { "送れませんでした: \(reason)" }
            public static let heading = "送信中のメッセージ"
            public static let discardExplain = "破棄すると、メッセージは会話に戻り、書き直せます。"
            public static let notKept = "このアプリにメッセージを残せなかったため、送っていません。もう一度お試しください。"
        }

        public enum Composer {
            public static let off = "このチームの設定では、メッセージを受け付けていません。"
            public static let notFromThisDevice = "このチームのノードは、このアプリの鍵の保管方法からのメッセージを受け付けません。"
            public static let noKey = "このアプリには署名する鍵がないため、メッセージを送れません。"
            public static let characters = "文字"
            public static func field(_ agent: String) -> String { "\(agent)へのメッセージ" }
            public static let send = "送信"
            public static let tooLong = "メッセージは 4,000 文字までです。"
            public static let hidden = "このメッセージには送れない文字があります。制御文字、または文字の表示を隠したり並べ替えたりする文字です。"
            public static let signInEnded = "サインインが切れています。サインインし直すと、続きを送ります。"
        }
    }
}
