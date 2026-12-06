import AgencyAPI
import Foundation

extension Ja {
    /// Conversations with agents (#808): what the screens say. The names are the glossary's: 会話, メッセージ, 返信, 話しかける. The reason of a failure is shown as the
    /// node or the network gave it, never reworded.
    public enum Talk {
        /// What Face ID says it is for.
        public static func faceIDReason(agent: String) -> String { "\(agent)へのメッセージに署名します。" }

        /// In the menu of a message: copies all of its words.
        public static let copyMessage = "メッセージをコピー"
        public static let title = "話しかけられるエージェント"
        public static let menu = "会話"
        public static let talkTo = "話しかける"
        /// In the pane beside the list, while no conversation is open.
        public static let choose = "会話を選んでください"
        public static let gone = "このエージェントとの会話は、いまは開けません。"
        public static func talkToAgent(_ label: String) -> String { "\(label)に話しかける" }
        public static let unavailable = "このノードはエージェントとの会話に対応していません。"
        public static let empty = "メッセージを受け取るエージェントはまだありません。メッセージを受け付けるようにするのは、チームのノードの管理者で、そのノードの設定ファイルで行います。"
        public static let teamsMissing = "次のチームを読めませんでした。そのエージェントは一覧にありません:"
        public static let awaitingReply = "返信待ち"
        public static let noConversation = "まだ何も書かれていません"
        public static func team(_ label: String) -> String { "チーム \(label)" }
        /// A team the node could not read, under the notice that its agents are not in the list.
        public static func missing(org: String, team: String) -> String { "\(org) / \(team)" }
        /// The list's name for a screen reader, and the name of one of its rows.
        public static let list = "エージェント"
        public static func open(_ label: String) -> String { "\(label)との会話を開く" }
        /// When a conversation last moved, and by what: a message of the owner's, or a reply. A kind this app does not know says the time alone.
        public static func last(_ kind: LastEntry.Kind, when: String) -> String {
            switch kind {
            case .message: "\(when)に送信"
            case .reply: "\(when)に返信"
            case .unknown: when
            }
        }

        /// The head of the list: the search and the choice of teams, what is counted, and the chips that take them off.
        public enum Head {
            public static let searchHint = "名前とチーム"
            /// With the node's search the messages are searched as well.
            public static let searchHintNode = "名前、チーム、メッセージ"
            public static let searching = "検索しています…"
            public static func searchFailed(_ reason: String) -> String { "検索できませんでした: \(reason)" }
            public static let searchBefore = "下は検索前の一覧です。"
            public static let searchAgain = "もう一度読み込む"
            public static let teams = "チーム"
            public static func agents(_ shown: Int) -> String { "\(JaFormat.integer(shown)) 体" }
            public static func waiting(_ shown: Int) -> String { "返信を待っている会話 \(JaFormat.integer(shown)) 件" }
            public static let noMatch = "あてはまるエージェントはいません。"
            public static func query(_ words: String) -> String { "「\(words)」" }
            public static func removeQuery(_ words: String) -> String { "検索「\(words)」を外す" }
            public static func removeTeam(_ label: String) -> String { "チームの絞り込み「\(label)」を外す" }
        }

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
        /// The head of the notice of an agent that is not running, and the notice under it.
        public static func awayTitle(_ label: String) -> String { "\(label)は起動していません。" }
        public static let away = "送ったメッセージは、起動するまで待ちます。1 時間たつと期限切れになり、あとから届くことはありません。"
        /// Above the box while the node says a reply is awaited.
        public static func waitingFor(_ label: String) -> String { "\(label)の返信を待っています" }
        /// The fold at the top of a long conversation: the earlier entries, and the way to the first of them.
        public static func earlier(_ count: Int) -> String { "前の \(JaFormat.integer(count)) 件を見る" }
        public static let toFirst = "最初の書き込みへ"
        /// The link from a conversation to the agent's place on the org screen.
        public static let seeInOrg = "組織で見る"
        /// Who an entry of the owner's says it is from, and an agent's reply.
        public static let youWrote = "あなた"
        public static func replyFrom(_ label: String) -> String { label }
        /// The note on a reply the agent wrote after a held one: the web's `talk.writtenAgain`.
        public static let writtenAgain = "止めた返信のあとで、書き直した返信です"
        public static let held = "この返信は止めました。秘密のような文字列が入っていたためです。中身は出しません。"
        public static let noReplyYet = "返信はまだありません"
        public static let readFailed = "会話を今は読み取れませんでした。表示しているのは最後に読み取れた内容です。"

        /// Where a message the node took is, in the glossary's words: the node's state, never the client's leg. A delivered message says nothing: it shows as written.
        public enum Message {
            public static func queued(_ agent: String) -> String { "\(agent)に届くのを待っています" }
            /// A message waiting for an agent that is not running: it expires after an hour if the agent does not start.
            public static func queuedAway(_ agent: String) -> String { "\(agent)に届くのを待っています。起動する前に 1 時間たつと、期限切れになります。" }
            public static let expired = "届きませんでした(期限切れ)"
            /// The node refused the message: the node's own words are not drawn after the sentence.
            public static let refused = "届きませんでした。ノードが受け付けませんでした。"
            public static let unknown = "今どこにあるか分かりません"
        }

        /// A message the node has not taken yet, kept on the device: the client's leg to its node.
        public enum Kept {
            public static let sending = Ja.Outbox.sending
            public static func retrying(nextInSeconds seconds: Int) -> String { Ja.Outbox.retrying(nextInSeconds: seconds) }
            public static func failed(_ reason: String) -> String { "送れませんでした: \(reason)" }
            public static let unreachable = "送れませんでした。ホームノードに届きません。"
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
            public static func placeholder(_ agent: String) -> String { "\(agent)に伝えたいことや、頼みたいことを書きます" }
            public static let send = "送る"
            public static let tooLong = "メッセージは 4,000 文字までです。"
            public static let hidden = "このメッセージには送れない文字があります。制御文字、または文字の表示を隠したり並べ替えたりする文字です。"
            /// A message that could not be signed because the sign-in ended: nothing was signed, kept or sent, and the words are still in the box.
            public static let signInEnded = "サインインが切れています。何も送っていません。サインインし直して、もう一度送ってください。書いた内容は、そのまま残っています。"
        }
    }
}
