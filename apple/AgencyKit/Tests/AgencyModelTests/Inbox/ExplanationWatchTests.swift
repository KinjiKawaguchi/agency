import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("A replaced explanation is shown before the owner decides")
struct ExplanationWatchTests {
    private func explanation(_ summary: String, about: String = "About.") throws -> Explanation {
        try JSONDecoder().decode(Explanation.self, from: Data("""
        {"summary":"\(summary)","background":{"about":"\(about)","whyNow":"","ifNobodyDecides":"","terms":[]},"parts":[]}
        """.utf8))
    }

    @Test("what the owner was shown holds nothing back, and a replacement holds deciding until they have read it")
    func held() throws {
        let first = try explanation("Decide this.")
        let watch = ExplanationWatch(seeing: first)
        #expect(!watch.isHeld(now: first), "the same explanation is no change")
        #expect(watch.isHeld(now: try explanation("Decide that.")), "a rewritten summary")
        #expect(watch.isHeld(now: try explanation("Decide this.", about: "Another.")), "a rewritten background")
    }

    @Test("an explanation that appears or goes is a change too")
    func appears() throws {
        let some = try explanation("Decide this.")
        #expect(ExplanationWatch(seeing: nil).isHeld(now: some) && ExplanationWatch(seeing: some).isHeld(now: nil))
        #expect(!ExplanationWatch(seeing: nil).isHeld(now: nil))
    }

    @Test("having read the new explanation, it is the one decisions are made on, and the next decision is confirmed once whatever the setting says")
    func acknowledged() throws {
        let first = try explanation("Decide this.")
        let second = try explanation("Decide that.")
        var watch = ExplanationWatch(seeing: first)
        #expect(!watch.isConfirmationForced)
        watch.acknowledge(now: second)
        #expect(!watch.isHeld(now: second) && watch.isConfirmationForced)
        watch.confirmationShown()
        #expect(!watch.isConfirmationForced, "after it, the setting is the owner's again")
        #expect(watch.isHeld(now: first), "a later change is a change again")
        watch.acknowledge(now: first)
        #expect(watch.isConfirmationForced)
    }

    @Test("saying they have read what has not changed forces nothing")
    func nothingToRead() throws {
        let first = try explanation("Decide this.")
        var watch = ExplanationWatch(seeing: first)
        watch.acknowledge(now: first)
        #expect(!watch.isConfirmationForced && !watch.isHeld(now: first))
    }

    @Test("while it is held, deciding and commenting are not offered, and picking and typing stay")
    func controls() throws {
        let item = try #require(Desk.openItems([Teams.team()]).first { $0.request.id == Teams.proposalID })
        let option = try #require(item.request.options.first)
        let draft = DeskDraft(text: "With a condition.", optionKey: option.key)
        let free = ReplyControls(item: item, draft: draft, isSending: false, isDeviceReady: true)
        #expect(free.canDecide && free.canComment)
        let held = ReplyControls(item: item, draft: draft, isSending: false, isDeviceReady: true, isHeld: true)
        #expect(held.canPick && !held.canDecide && !held.canComment)
    }

    @Test("the words are the ones agreed with the web")
    func words() {
        #expect(Ja.InboxItem.explanationChanged == "説明が書き換えられました。もう一度読んでから、決めてください。")
        #expect(Ja.InboxItem.explanationChangedRead == "読みました")
    }
}
