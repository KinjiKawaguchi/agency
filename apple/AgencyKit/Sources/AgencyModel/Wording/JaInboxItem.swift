import Foundation

extension Ja {
    /// One request of the inbox, open: its heading, the box to decide, and its posts (the web's `desk.inbox.detail`, `box`, `thread` and `confirm.chose`).
    public enum InboxItem {
        public static func from(_ name: String, when: String) -> String { "\(name) から · \(when)" }
        public static func blocked(_ count: Int) -> String { "メンバー \(count) 人が、これが決まるまで先に進めません" }
        public static let you = "あなた"
        public static let nothingOpen = "左の一覧から、1 件を開いてください。"

        // The box to decide
        public static let options = "選択肢"
        public static let recommended = "起案者のおすすめ"
        public static let replyLabel = "返信（選ばずに書いてもよい）"
        public static func commentLabel(from name: String) -> String {
            "コメント（任意）。質問も、ここに書きます。決めずに送ると、\(name) に届き、返信を待ちます。決めるときに書くと、補足になります。"
        }
        /// Over the box that opens once an option is chosen: what is written goes with the decision.
        public static let decisionComment = "コメント（任意）。決めるときの補足になります。"
        public static let decide = "決める"
        public static let reply = "返信する"
        public static func decideWith(_ option: String) -> String { "「\(option)」で決める" }
        public static func replyWith(_ option: String) -> String { "「\(option)」で返信する" }
        public static let comment = "コメントを送る"
        /// A button's help: what it does, and the keys that do it from the note (the web's `box.withSendKey`, with the key of an Apple keyboard).
        public static func withSendKey(_ action: String) -> String { "\(action)（⌘ Enter）" }
        /// A button's help: what it does, and the single key that does it (the inbox's keys for a hardware keyboard).
        public static func withKey(_ action: String, key: String) -> String { "\(action)（\(key)）" }
        public static let nextRequest = "次のリクエストを開く"
        public static let previousRequest = "前のリクエストを開く"
        public static let closeRequest = "リクエストを閉じる"
        /// Next to the box, once the note passes what the node takes.
        public static func commentOverLimit(_ over: Int) -> String {
            "コメントは \(JaFormat.integer(CommentLimit.characters)) 文字までです。\(JaFormat.integer(over)) 文字超えています。"
        }
        public static let needOption = "決めるには、選択肢を選んでください。"
        public static func chose(_ choice: String) -> String { "「\(choice)」を選びました。" }

        // The bar at the bottom, and the sheet it opens
        public static let barLabel = "決める・コメント"
        public static let decideOrComment = "決める・コメントする"
        public static let barComment = "コメント"
        public static let sheetTitle = "決める"
        public static let close = "閉じる"

        // The explanation the author wrote: the headings are the app's, the texts are the author's
        public static let explanationBackground = "この判断の背景"
        public static let explanationAbout = "何の話"
        public static let explanationWhyNow = "なぜ今"
        public static let explanationIfNobodyDecides = "決めないと"
        public static let explanationTerms = "言葉"
        /// The heading of the author's caution: whose it is is said (the web's words, `explanation.caution`).
        public static func explanationCaution(author: String) -> String { "\(author) の注意" }
        /// The heading of the author's mock, a design's page the author made, drawn in a frame of its own: whose it is is said.
        public static func explanationMock(author: String) -> String { "\(author) のモック" }
        /// The band over the author's page, which runs in a frame of its own: whose it is is said, and that it is not a screen of the app (the web's words, `inbox.page`).
        public static func page(author: String) -> String { "\(author) のページ" }
        public static let pageNotApp = "アプリの画面ではありません"
        public static let pageDrawing = "ページを表示しています…"
        /// What stands in the page's place, over the author's words for what it shows, when it cannot be drawn here or was closed.
        public static let pageNotDrawn = "ここではページを表示できませんでした。内容は次のとおりです。"
        public static let pageEnded = "ページが応答しなくなったため、閉じました。内容は次のとおりです。"
        /// Under the page: a page that is hidden is not drawn and may be ended.
        public static let pageHiddenNote = "隠れたまま 60 秒を超えたページは、閉じることがあります。"
        /// The column the author recommends in a table, and which way the author says a change goes: said in words as well as in a colour.
        public static let explanationRecommended = "起案者のおすすめ"
        public static let explanationEffectBetter = "起案者は、良い変化としています。"
        public static let explanationEffectWorse = "起案者は、悪い変化としています。"
        public static let explanationDone = "（済み）"
        public static let explanationTodo = "（これから）"
        /// A replaced explanation, shown before the owner decides on it.
        public static let explanationChanged = "説明が書き換えられました。もう一度読んでから、決めてください。"
        public static let explanationChangedRead = "読みました"

        // The confirmation before a decision is signed and sent, and its row in the settings. The hint names how the device confirms (`Ja.Key.by`) where the web's says the browser.
        public static let confirmLabel = "送信の確認"
        public static let confirmTitle = "この内容で送ります"
        public static let commentOnly = "コメントだけを送ります。"
        public static func note(_ text: String) -> String { "補足: \(text)" }
        /// `protection` is how this device's key asks the person to confirm: "Face ID かパスコードで", "Touch ID か Mac のパスワードで", and so on.
        public static func confirmHint(_ protection: KeyProtection) -> String {
            "\(Ja.Key.by(protection))署名してから、チームのノードへ送ります。署名のあとは取り消せません。この確認は、下で表示しないことを選ぶまで、決めるたびに出ます。"
        }
        public static let confirmSkip = "次回から、この確認を表示しない（設定でいつでも戻せます）"
        public static let confirmSend = "署名して送る"
        public static let confirmCancel = "やめる"
        public static let confirmRow = "決める前の確認"
        public static let confirmShown = "表示する"
        public static let confirmHidden = "表示しない"

        // What was decided lately
        public static let decidedFailed = "送信できませんでした"
        public static let resend = "再送信"
        public static let discard = "破棄"
        /// What happened to a decision the node received and refused for good, above the reason as the node gave it.
        public static let decidedRefused = "ノードが決定を受け付けませんでした。"
        public static let discardNote = "破棄すると、書いた内容つきでリクエストが一覧に戻ります。"
        /// Of words sent with no option picked, which may be a comment: its request never left the list.
        public static let discardWordsNote = "破棄すると、書いた内容が戻ります。"
        public static let decidedExpired = "署名から 7 日を過ぎています。破棄して、もう一度決めてください。"
        public static let decidedSignInEnded = "サインインが切れています。サインインし直すと、この決定を送ります。"

        // The posts
        public static let threadLabel = "説明と返信、新しいものが上"
        public static let jumpToFirst = "最初の説明へ ↓"
        public static func showOlder(_ count: Int) -> String { "さらに古い \(count) 件を表示" }
        public static let foldOlder = "古い投稿をたたむ"

        // The places of a request's page (docs/glossary.md, "Place", "Page's recommendation")
        /// The place of the page a post is about, above its words.
        public static func aboutPlace(_ heading: String) -> String { "「\(heading)」について" }
        public static let placeLabel = "ページの箇所について"
        public static let wholeRequest = "リクエスト全体"
        public static let placeComments = "ページへのコメント"
        public static let placeCommentsNone = "ページの箇所についてのコメントは、まだありません。書くときに箇所を選べます。"
        public static let placeNotInPage = "今のページにはない箇所です"
        /// What the page recommends, told as the page's: it decides nothing.
        public static func pageRecommends(_ author: String, option: String) -> String {
            "\(author) のページは「\(option)」を推奨しています。これだけでは決まりません。決めるのは、このアプリで署名する、ここの「決める」だけです。"
        }
        public static let pageRecommendsMark = "ページの推奨"

        // A request with a page: the page is the main pane, and its thread and comments are in a drawer (docs/glossary.md, "Pin", "Comments on the page")
        public static let drawer = "スレッドとページへのコメント"
        public static func openDrawer(messages: Int, comments: Int) -> String { "スレッド（\(messages)）とページへのコメント（\(comments)）" }
        public static func thread(_ count: Int) -> String { count == 0 ? "スレッド" : "スレッド（\(count)）" }
        public static func pageComments(_ count: Int) -> String { count == 0 ? "ページへのコメント" : "ページへのコメント（\(count)）" }
    }
}
