import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The bar to decide at the bottom of an open request")
struct DecideBarTests {
    private func item(_ id: String) throws -> DeskItem {
        try #require(Desk.openItems([Teams.team()]).first { $0.request.id == id })
    }

    @Test("before anything is picked, a request that is decided has one button for both, and a question has one for replying")
    func open() throws {
        let proposal = DecideBar(item: try item(Teams.proposalID), draft: DeskDraft())
        #expect(!proposal.isReady && proposal.mainLabel == "決める・コメントする" && !proposal.showsComment)
        let question = DecideBar(item: try item(Teams.questionID), draft: DeskDraft())
        #expect(!question.isReady && question.mainLabel == "返信する" && !question.showsComment)
    }

    @Test("with an option picked, the bar says what the button decides and offers the comment beside it")
    func picked() throws {
        let proposal = try item(Teams.proposalID)
        let option = try #require(proposal.request.options.first)
        let bar = DecideBar(item: proposal, draft: DeskDraft(optionKey: option.key))
        #expect(bar.isReady && bar.mainLabel == "「\(option.text)」で決める" && !bar.showsComment, "nothing is written, so the box offers no comment")
        let withWords = DecideBar(item: proposal, draft: DeskDraft(text: "With a condition.", optionKey: option.key))
        #expect(withWords.isReady && withWords.mainLabel == "「\(option.text)」で決める" && withWords.showsComment, "the box offers the comment beside the decision once there are words")
        let unknown = DecideBar(item: proposal, draft: DeskDraft(optionKey: "not-an-option"))
        #expect(!unknown.isReady, "a key the request does not have is no pick")
    }

    @Test("words alone: a request that is decided can be commented on and not decided, a question with options the same, and spaces alone are nothing")
    func words() throws {
        let proposal = DecideBar(item: try item(Teams.proposalID), draft: DeskDraft(text: "Let us talk first."))
        #expect(proposal.isReady && proposal.mainLabel == "決める・コメントする" && proposal.showsComment, "the box offers the comment and not the decision")
        let question = try item(Teams.questionID)
        let words = DecideBar(item: question, draft: DeskDraft(text: "Postgres."))
        #expect(words.isReady && words.mainLabel == "返信する" && words.showsComment, "a question with options is commented on with words alone, as in the box")
        let option = try #require(question.request.options.first)
        #expect(DecideBar(item: question, draft: DeskDraft(optionKey: option.key)).mainLabel == "「\(option.text)」で返信する")
        #expect(!DecideBar(item: question, draft: DeskDraft(text: "   \n")).isReady, "spaces alone are no answer")
    }

    @Test("the bar and the box say the same for every kind of request and every draft: the bar is made from what the box offers")
    func agrees() throws {
        let items = try [Teams.proposalID, Teams.questionID, Teams.decisionID].map(item)
        for item in items {
            let key = item.request.options.first?.key
            for draft in [DeskDraft(), DeskDraft(optionKey: key), DeskDraft(text: "Words."), DeskDraft(text: "Words.", optionKey: key), DeskDraft(text: " \n")] {
                let bar = DecideBar(item: item, draft: draft)
                let box = ReplyControls(item: item, draft: draft, isSending: false, isDeviceReady: true)
                #expect(bar.showsComment == box.canComment, "\(item.request.kind) \(draft): the comment button")
                #expect(bar.isReady == (box.canDecide || box.canComment), "\(item.request.kind) \(draft): ready")
                if box.canDecide { #expect(bar.mainLabel == box.decideLabel, "\(item.request.kind) \(draft): the label of what is sent") }
            }
        }
    }

    @Test("the bar is shown only while the box is out of sight, and only for what the viewer can answer here")
    func shown() throws {
        let mine = try item(Teams.proposalID)
        #expect(DecideBar.isShown(item: mine, boxBottom: -40))
        #expect(!DecideBar.isShown(item: mine, boxBottom: 300), "the box is in sight")
        #expect(!DecideBar.isShown(item: mine, boxBottom: nil), "no box has been drawn")
        let others = try #require(Desk.openItems([Teams.team(addRequests: [Teams.request(to: "frontend")])]).first { $0.group == .others })
        #expect(!DecideBar.isShown(item: others, boxBottom: -40), "a request of someone else has no box")
        // The viewer's own, in a kind the app cannot answer: its box is the words that it cannot be answered here, and a bar would open nothing.
        let team = Teams.team(mine: ["r-future"], addRequests: [[
            "id": "r-future", "kind": "vote", "title": "Vote", "context": "c", "from": "backend", "createdAt": "2026-11-24T12:00:00Z", "blocks": [],
            "options": [], "answerWith": ["kind": "prioritize", "target": "r-future"],
        ]])
        let unanswerable = try #require(Desk.openItems([team]).first { $0.request.id == "r-future" })
        #expect(unanswerable.isMine && !unanswerable.isAnswerableHere && !DecideBar.isShown(item: unanswerable, boxBottom: -40))
    }
}
