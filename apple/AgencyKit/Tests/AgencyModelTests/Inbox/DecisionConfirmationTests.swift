import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class MemoryConfirmation: DecisionConfirmationStorage, @unchecked Sendable {
    private let lock = NSLock()
    private var kept: Bool?
    private var _saves = 0

    init(_ kept: Bool? = nil) { self.kept = kept }
    var saves: Int { lock.withLock { _saves } }
    func load() -> Bool? { lock.withLock { kept } }
    func save(_ isRequired: Bool) { lock.withLock { kept = isRequired; _saves += 1 } }
}

@MainActor
@Suite("The confirmation before deciding")
struct DecisionConfirmationTests {
    @Test("the owner is asked until they say otherwise, and what they said is kept on the device")
    func value() {
        let storage = MemoryConfirmation()
        let confirmation = DecisionConfirmation(storage: storage)
        #expect(confirmation.isRequired, "the first decision is confirmed")
        confirmation.set(isRequired: false)
        #expect(!confirmation.isRequired && DecisionConfirmation(storage: storage).isRequired == false)
        confirmation.set(isRequired: true)
        #expect(confirmation.isRequired && DecisionConfirmation(storage: storage).isRequired, "the setting brings it back")
    }

    @Test("a value that is already so is not written again")
    func same() {
        let storage = MemoryConfirmation(true)
        let confirmation = DecisionConfirmation(storage: storage)
        confirmation.set(isRequired: true)
        #expect(storage.saves == 0)
        confirmation.set(isRequired: false)
        confirmation.set(isRequired: false)
        #expect(storage.saves == 1)
    }

    @Test("it is told what is about to be sent: the request, what was chosen, or that only a comment goes, and what was written with it")
    func summary() throws {
        let item = try #require(Desk.openItems([Teams.team()]).first { $0.request.id == Teams.proposalID })
        let option = try #require(item.request.options.first)
        let chosen = ConfirmationSummary(item: item, reply: .choose(optionKey: option.key, note: "With a condition."))
        #expect(chosen.title == item.request.title && chosen.place == "acme / app")
        #expect(chosen.line == "「\(option.text)」を選びました。" && chosen.note == "With a condition.")
        #expect(ConfirmationSummary(item: item, reply: .choose(optionKey: option.key, note: "  \n")).note == nil, "spaces alone are no note")
        let comment = ConfirmationSummary(item: item, reply: .comment("A question first."))
        #expect(comment.line == "コメントだけを送ります。" && comment.note == "A question first.")
        let question = try #require(Desk.openItems([Teams.team()]).first { $0.request.id == Teams.questionID })
        let answer = ConfirmationSummary(item: question, reply: .answer("Postgres."))
        #expect(answer.line.isEmpty && answer.note == "Postgres.")
    }

    @Test("the words are the web's, with Face ID where it says the browser")
    func words() {
        #expect(Ja.InboxItem.confirmTitle == "この内容で送ります" && Ja.InboxItem.confirmLabel == "送信の確認")
        #expect(Ja.InboxItem.confirmSkip == "次回から、この確認を表示しない（設定でいつでも戻せます）")
        #expect(Ja.InboxItem.confirmSend == "署名して送る" && Ja.InboxItem.confirmCancel == "やめる")
        #expect(Ja.InboxItem.confirmHint(.faceID).hasPrefix("Face ID で署名してから") && Ja.InboxItem.confirmHint(.faceID).hasSuffix("この確認は、下で表示しないことを選ぶまで、決めるたびに出ます。"))
        #expect(Ja.InboxItem.confirmRow == "決める前の確認" && Ja.InboxItem.confirmShown == "表示する" && Ja.InboxItem.confirmHidden == "表示しない")
    }
}
