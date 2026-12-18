import AgencyAPI
import AgencyProtocol
import Foundation

/// The words of the app, in Japanese, taken from the web client (`web/src/i18n/ja/`) where it has them.
/// They are plain Swift so they are tested on every platform, and the screens only place them.
/// Nothing here describes keys or shortcuts: the phone has no keyboard to explain.
public enum Ja {
    public enum Desk {
        public static let title = "インボックス"
        /// The desk opened on one team, in the web's words (`desk.scope`): that it shows only it, and the way back to every team.
        public static func onlyTeam(_ label: String) -> String { "\(label) だけを表示しています。" }
        /// The desk was asked for a team the account does not have: it shows every team, and says so.
        public static func noSuchTeam(_ id: String) -> String { "チーム「\(id)」はありません。すべてのチームを表示しています。" }
        public static let showAllTeams = "すべてのチームを表示"
        public static let empty = "待っているものはありません。チームからの新しいリクエストは、ここに出ます。"
        public static let nothingToDecide = "今、あなた宛てのリクエストはありません。"
        public static let loading = "読み込み中…"
        public static let reload = "再読み込み"
        public static let signInEnded = "サインインの有効期限が切れました。もう一度サインインしてください。"
        public static let signInAgain = "サインインし直す"
        /// The sign-in the first launch asks for, which the owner may have closed: nothing has ended, so it is not said to have.
        public static let notSignedInYet = "まだサインインしていません。サインインすると、あなた宛てのリクエストが出ます。"
        public static let signIn = "サインインする"
        public static let signInNoWindow = "サインインの画面を開けませんでした。もう一度「サインインし直す」を押してください。"
        public static let signInUnavailable = "このノードでは、アプリからのサインインを使えません。ノードの設定を確認してください。"
        public static let settings = "設定"
        public static let changeNode = "このホームノードから出る"
        public static let homeNode = "ホームノード"
        public static let close = "閉じる"

        /// A request addressed to a seat or an external party that the viewer answers for: whom it is for (the web's words).
        public static func answerFor(_ label: String) -> String { "\(label) の代理回答" }
        public static func unreadableTeam(_ team: String, reason: String) -> String { "\(team) を読み込めませんでした: \(reason)" }
        public static func loadFailed(_ reason: String) -> String { "ノードに接続できません: \(reason)" }

        /// The reason sits inside the sentence, so it is one line: a line break of the node's is `?`, as in every label (`NodeLabel.shown`).
        public static func staleCopy(when: String, reason: String) -> String {
            "このチームは \(when) に読んだ写しを表示しています。チームのノードに接続できません: \(PeerText.shown(reason))"
        }

        public static func neverRead(reason: String) -> String { "このチームのノードはまだ読めていません: \(PeerText.shown(reason))" }

        /// The same two lines when the node gave a code the app knows: the cause is the code's own sentence (`Ja.ReasonCodes`), and none of the node's text is drawn.
        public static func staleCopyFor(when: String, cause: String) -> String { "このチームは \(when) に読んだ写しを表示しています。\(cause)" }

        public static func neverReadFor(cause: String) -> String { "このチームは、まだ読めていません。\(cause)" }

        /// The one line over the inbox (`InboxNotice`), the web's words.
        public static func noticeCopy(when: String) -> String { "\(when) に読んだ写し" }
        public static let noticeUnread = "まだ読めていません"
    }

    public enum Paper {
        public static let queued = "保存しました。チームのノードが休止中なので、起動したときに届きます。"
        public static let cannotAnswerHere = "このリクエストには、このアプリではまだ答えられません。アプリを新しくするか、ほかのブラウザやアプリで答えてください。"

        /// What the main button of a request says: a question is replied to, every other request is decided.
        public static func verb(_ kind: Request.Kind) -> String {
            kind == .question ? Ja.InboxItem.reply : Ja.InboxItem.decide
        }

        /// What Face ID says it is for: the action, then the request's title.
        public static func faceIDReason(_ decision: PreparedDecision) -> String {
            if decision.isNewTicket { return Ja.NewTask.faceIDReason(NodeLabel.shown(decision.title)) }
            let action = decision.isComment ? "コメントを送る" : decision.kind.map(verb) ?? Ja.Tickets.setPriority
            return "\(action): \(NodeLabel.shown(decision.title))"
        }

        public static func readDocument(characters: Int) -> String { "本文を読む (約 \(characters) 文字)" }
        public static func sendFailed(_ reason: String) -> String { "送れませんでした: \(reason)" }
        public static func team(org: String, team: String) -> String { "\(org) / \(team)" }
    }

    public enum Device {
        public static let heading = "このアプリを追加してください"
        public static let why = "決めたり、コメントしたりするには、このアプリの鍵をあなたの組織に追加する必要があります。読むだけなら、今のままでも使えます。"
        public static let add = "このアプリを追加する"
        public static let adding = "申し込み中…"
        public static let ready = "このアプリは追加されています。"
        public static let label = "iPhone"
        public static let ipadLabel = "iPad"
        /// What this device is called in the list of devices.
        public static func label(isPad: Bool) -> String { isPad ? ipadLabel : label }
        public static let macLabel = "Mac"
        public static let reset = "このアプリの鍵を作り直す"
        public static let resetConfirm = "作り直す"

        public static func notAdded(org: String) -> String { "このアプリは \(org) に追加されていません。先にこのアプリを追加してください。" }
        public static func failed(_ reason: String) -> String { "このアプリの追加の状態を調べられませんでした: \(reason)" }
    }

    public enum Recent {
        /// A decision that answered for a seat or an external party (the web's words).
        public static func answeredFor(_ label: String) -> String { "\(label) の代理回答をしました。" }
        public static func state(_ state: DecisionState) -> String {
            switch state {
            case .applied: "反映済み"
            case .delivered: "届きました"
            case .queued: "保存済み・未配達"
            case .refused: "断られました"
            case .unknown: "状態を読み取れません"
            }
        }

        public static func chose(_ choice: String) -> String { "「\(choice)」を選びました。" }
        public static let commented = "コメントしました。"

        public static func refusedDetail(_ reason: String) -> String { "チームのノードが受け付けませんでした: \(reason)" }
        public static func unavailable(_ reason: String) -> String { "最近の決定を読み込めませんでした: \(reason)" }
    }
}

/// How long ago something happened, as the web client says it.
public enum Ago {
    public static let justNow = "たった今"

    public static func text(from date: Date, now: Date) -> String {
        let delta = date.timeIntervalSince(now)
        let size = abs(delta)
        let isPast = delta <= 0
        if size < 60 { return justNow }
        let (count, unit) = size < 3600 ? (WireNumber.rounded(size / 60), "分") : size < 2 * 86_400 ? (WireNumber.rounded(size / 3600), "時間") : (WireNumber.rounded(size / 86_400), "日")
        return "\(count) \(unit)\(isPast ? "前" : "後")"
    }

    /// The time in the fewest words, for a row that has no room for a sentence: `20 分`, `3 時間`, `2 日`, and 「たった今」 under a minute, whether it was before `now` or after.
    public static func short(from date: Date, now: Date) -> String {
        let size = abs(date.timeIntervalSince(now))
        if size < 60 { return justNow }
        let (count, unit) = size < 3600 ? (WireNumber.rounded(size / 60), "分") : size < 2 * 86_400 ? (WireNumber.rounded(size / 3600), "時間") : (WireNumber.rounded(size / 86_400), "日")
        return "\(count) \(unit)"
    }
}
