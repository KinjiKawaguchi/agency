import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("Wording")
struct WordingTests {
    private let now = Date(timeIntervalSince1970: 1_795_521_600)

    @Test("leaving a home node names it and says what goes and what stays")
    func leaveMessage() {
        let words = Ja.HomeNodes.leaveMessage("node.example.com")
        #expect(words.hasPrefix("node.example.com のサインインを"), "the node is named first")
        #expect(words.contains("通知は、先に止めます") && words.contains("鍵と書きかけの下書きは残り") && words.contains("一覧に残ります"))
        #expect(Ja.HomeNodes.leaveConfirm == "出る")
    }

    @Test("how long ago, as the web client says it")
    func ago() {
        func ago(_ seconds: Double) -> String { Ago.text(from: now.addingTimeInterval(-seconds), now: now) }
        #expect(ago(0) == "たった今")
        #expect(ago(59) == "たった今")
        #expect(ago(60) == "1 分前")
        #expect(ago(59 * 60) == "59 分前")
        #expect(ago(3600) == "1 時間前")
        #expect(ago(47 * 3600) == "47 時間前")
        #expect(ago(2 * 86_400) == "2 日前")
        #expect(ago(10 * 86_400) == "10 日前")
        #expect(Ago.text(from: now.addingTimeInterval(300), now: now) == "5 分後")
    }

    @Test("how long ago in the fewest words, as the web's short format says it: no sentence, no direction")
    func shortAgo() {
        func short(_ seconds: Double) -> String { Ago.short(from: now.addingTimeInterval(-seconds), now: now) }
        #expect(short(0) == "たった今" && short(59) == "たった今")
        #expect(short(60) == "1 分" && short(20 * 60) == "20 分" && short(59 * 60) == "59 分")
        #expect(short(3600) == "1 時間" && short(3 * 3600) == "3 時間" && short(47 * 3600) == "47 時間")
        #expect(short(2 * 86_400) == "2 日" && short(10 * 86_400) == "10 日")
        #expect(Ago.short(from: now.addingTimeInterval(300), now: now) == "5 分", "a time ahead is said the same: the row does not say before or after")
    }

    @Test("the button of a request says it is decided, or for a question replied to, whatever the option")
    func verbs() {
        #expect([Request.Kind.proposal, .question, .pendingDecision, .unknown].map(Ja.Paper.verb) == ["決める", "返信する", "決める", "決める"])
        #expect(Ja.InboxItem.decideWith("承認") == "「承認」で決める" && Ja.InboxItem.replyWith("承認") == "「承認」で返信する")
    }

    @Test("the tab names are the web client's navigation labels")
    func tabs() {
        #expect(Ja.Tabs.desk == "インボックス")
    }

    @Test("the pairing card says how the device gets approved, by labels or by the node's command")
    func pairing() {
        #expect(Ja.Pairing.instruction(.fromDevices(labels: ["MacBook"])) == "MacBookで Agency を開き、「設定」の「署名に使うブラウザとアプリ」で、このコードのリクエストを承認してください。")
        #expect(Ja.Pairing.instruction(.fromDevices(labels: ["MacBook", "iPad"])) == "MacBook、iPad のどれかで Agency を開き、「設定」の「署名に使うブラウザとアプリ」で、このコードのリクエストを承認してください。")
        #expect(Ja.Pairing.instruction(.atTheNode(command: "agency device-add --dir /srv/agency"))
            == "ノードを動かしているマシンで、「agency device-add --dir /srv/agency」を実行し、表示されたコードを確かめて承認してください。")
        #expect(Ja.Pairing.compare.contains("1 文字でも違えば承認しないでください"))
        #expect(Ja.Pairing.autoUpdate.contains("自動"))
    }

    @Test("the words never explain a keyboard", arguments: [
        Ja.InboxItem.commentLabel(from: "Lead"), Ja.InboxItem.replyLabel, Ja.Key.confirmSend(.faceID), Ja.Key.confirmSend(.touchIDOrPassword), Ja.Desk.empty,
    ])
    func noKeyboardHints(text: String) {
        for word in ["キー", "ショートカット", "Enter", "Cmd", "Ctrl", "⌘"] {
            #expect(!text.contains(word))
        }
    }
}

@Suite("MarkdownBlock")
struct MarkdownBlockTests {
    @Test("headings, paragraphs, lists, quotes and code")
    func blocks() {
        let document = """
        # Plan
        Two lines
        of text.

        - first
        * second
        1. one
        12. twelve
        > quoted
        ```
        let x = 1
        ```
        ## Next
        """
        #expect(MarkdownBlock.parse(document) == [
            .heading(level: 1, text: "Plan"),
            .paragraph("Two lines\nof text."),
            .bullet("first"), .bullet("second"),
            .numbered(number: 1, text: "one"), .numbered(number: 12, text: "twelve"),
            .quote("quoted"),
            .code("let x = 1"),
            .heading(level: 2, text: "Next"),
        ])
    }

    @Test("raw HTML, links and images stay text; nothing is interpreted")
    func rawHTML() {
        let blocks = MarkdownBlock.parse("<script>alert(1)</script>\n[a](https://evil.example) ![i](https://evil.example/x.png)")
        #expect(blocks == [.paragraph("<script>alert(1)</script>\n[a](https://evil.example) ![i](https://evil.example/x.png)")])
    }

    @Test("an agent's reply with a fenced block, a list and inline code is read as those blocks, and its HTML stays text")
    func reply() {
        let reply = """
        Run `make test` first:
        ```swift
        let x = "<b>1</b>"
        ```
        - one `a`
        - two
        <img src=x onerror=alert(1)>
        """
        #expect(MarkdownBlock.parse(reply) == [
            .paragraph("Run `make test` first:"),
            .code("let x = \"<b>1</b>\""),
            .bullet("one `a`"), .bullet("two"),
            .paragraph("<img src=x onerror=alert(1)>"),
        ])
    }

    @Test("a hash without a space, a dash without a space and a number without a dot are text")
    func notBlocks() {
        #expect(MarkdownBlock.parse("#tag\n-5 degrees\n2024 was") == [.paragraph("#tag\n-5 degrees\n2024 was")])
        #expect(MarkdownBlock.parse("####### seven") == [.paragraph("####### seven")])
    }

    @Test("two backticks are inline code, not a fence; and a number too long for an Int is text")
    func inlineAndHuge() {
        #expect(MarkdownBlock.parse("``code`` first") == [.paragraph("``code`` first")])
        #expect(MarkdownBlock.parse("99999999999999999999. text") == [.paragraph("99999999999999999999. text")])
    }

    @Test("an unclosed code fence is closed at the end, and CRLF and Japanese text are kept")
    func edges() {
        #expect(MarkdownBlock.parse("```\r\nabc") == [.code("abc")])
        #expect(MarkdownBlock.parse("# 見出し\r\n本文です。") == [.heading(level: 1, text: "見出し"), .paragraph("本文です。")])
        #expect(MarkdownBlock.parse("") == [])
    }
}
