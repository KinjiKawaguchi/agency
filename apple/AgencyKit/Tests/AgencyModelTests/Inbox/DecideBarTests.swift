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
        #expect(bar.isReady && bar.mainLabel == "「\(option.text)」で決める" && bar.showsComment)
        let unknown = DecideBar(item: proposal, draft: DeskDraft(optionKey: "not-an-option"))
        #expect(!unknown.isReady, "a key the request does not have is no pick")
    }

    @Test("a request that is decided is not ready with words alone, and a question is")
    func words() throws {
        let proposal = DecideBar(item: try item(Teams.proposalID), draft: DeskDraft(text: "Let us talk first."))
        #expect(!proposal.isReady && proposal.mainLabel == "決める・コメントする")
        let question = try item(Teams.questionID)
        let answered = DecideBar(item: question, draft: DeskDraft(text: "Postgres."))
        #expect(answered.isReady && answered.mainLabel == "返信する" && !answered.showsComment)
        let option = try #require(question.request.options.first)
        #expect(DecideBar(item: question, draft: DeskDraft(optionKey: option.key)).mainLabel == "「\(option.text)」で返信する")
        #expect(!DecideBar(item: question, draft: DeskDraft(text: "   \n")).isReady, "spaces alone are no answer")
    }

    @Test("the bar is shown only while the box is out of sight, and only for what the viewer can answer here")
    func shown() throws {
        let mine = try item(Teams.proposalID)
        #expect(DecideBar.isShown(item: mine, boxBottom: -40))
        #expect(!DecideBar.isShown(item: mine, boxBottom: 300), "the box is in sight")
        #expect(!DecideBar.isShown(item: mine, boxBottom: nil), "no box has been drawn")
        let others = try #require(Desk.openItems([Teams.team(addRequests: [Teams.request(to: "frontend")])]).first { $0.group == .others })
        #expect(!DecideBar.isShown(item: others, boxBottom: -40), "a request of someone else has no box")
    }
}
