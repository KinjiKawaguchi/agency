import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("CommentLimit")
struct CommentLimitTests {
    private let team = Teams.team()

    private func question() throws -> DeskItem {
        try #require(Desk.openItems([team]).first { $0.request.id == Teams.questionID })
    }

    private func controls(_ text: String, option: String? = nil) throws -> ReplyControls {
        ReplyControls(item: try question(), draft: DeskDraft(text: text, optionKey: option), isSending: false, isDeviceReady: true)
    }

    @Test("the limit is what the node takes")
    func limit() {
        #expect(CommentLimit.characters == 4000)
    }

    @Test("at the limit it is not over, one over it is over by one")
    func edge() {
        #expect(CommentLimit.over(String(repeating: "a", count: 3999)) == 0)
        #expect(CommentLimit.over(String(repeating: "a", count: 4000)) == 0)
        #expect(CommentLimit.over(String(repeating: "a", count: 4001)) == 1)
        #expect(CommentLimit.over(String(repeating: "あ", count: 4204)) == 204)
    }

    @Test("emoji count as one character each, not as UTF-16 units")
    func emoji() {
        let letters = String(repeating: "a", count: 3999)
        #expect(CommentLimit.over(letters + "🙂") == 0)
        #expect(CommentLimit.over(letters + "🙂🙂") == 1)
        #expect(CommentLimit.over(String(repeating: "🙂", count: 4000)) == 0)
        #expect(CommentLimit.over(String(repeating: "🙂", count: 4001)) == 1)
    }

    @Test("spaces around the note are not counted, as it is signed trimmed")
    func trimmed() {
        #expect(CommentLimit.over("  \n" + String(repeating: "a", count: 4000) + "\u{3000} ") == 0)
        #expect(CommentLimit.over("  " + String(repeating: "a", count: 4001)) == 1)
        #expect(CommentLimit.over(String(repeating: " ", count: 5000)) == 0)
    }

    @Test("over the limit neither button is ready, at the limit both are")
    func buttons() throws {
        let atLimit = try controls(String(repeating: "a", count: 4000), option: "a")
        #expect(atLimit.canDecide && atLimit.canComment && atLimit.overLimit == 0)
        let over = try controls(String(repeating: "a", count: 4001), option: "a")
        #expect(!over.canDecide && !over.canComment && over.overLimit == 1)
        let commentOnly = try controls(String(repeating: "a", count: 4001))
        #expect(!commentOnly.canComment && commentOnly.overLimit == 1)
        #expect(commentOnly.canPick)
    }

    @Test("the line names the limit and how far over, with separators")
    func words() {
        #expect(Ja.InboxItem.commentOverLimit(1) == "コメントは 4,000 文字までです。1 文字超えています。")
        #expect(Ja.InboxItem.commentOverLimit(1204) == "コメントは 4,000 文字までです。1,204 文字超えています。")
    }
}
