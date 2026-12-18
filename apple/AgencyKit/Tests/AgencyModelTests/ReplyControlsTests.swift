import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("ReplyControls")
struct ReplyControlsTests {
    private let team = Teams.team()

    private func item(_ id: String, in team: Team? = nil) throws -> DeskItem {
        try #require(Desk.openItems([team ?? self.team]).first { $0.request.id == id })
    }

    private func controls(_ item: DeskItem, _ draft: DeskDraft = DeskDraft(), sending: Bool = false, ready: Bool = true) -> ReplyControls {
        ReplyControls(item: item, draft: draft, isSending: sending, isDeviceReady: ready)
    }

    @Test("with options: nothing to decide until one is picked; a note alone can only be a comment")
    func withOptions() throws {
        let question = try item(Teams.questionID)
        let none = controls(question)
        #expect(none.canPick && !none.canDecide && none.showsComment && !none.canComment)
        let note = controls(question, DeskDraft(text: "待って"))
        #expect(!note.canDecide && note.canComment)
        let picked = controls(question, DeskDraft(optionKey: "a"))
        #expect(picked.canDecide && !picked.canComment)
        let both = controls(question, DeskDraft(text: "条件つき", optionKey: "a"))
        #expect(both.canDecide && both.canComment)
    }

    @Test("Command-Return presses the comment for words with no option picked, and the main button otherwise, as the web's key does")
    func returnKey() throws {
        let question = try item(Teams.questionID)
        #expect(controls(question).returnSends == .comment)
        #expect(controls(question, DeskDraft(text: "待って")).returnSends == .comment)
        #expect(controls(question, DeskDraft(optionKey: "a")).returnSends == .decide)
        #expect(controls(question, DeskDraft(text: "条件つき", optionKey: "a")).returnSends == .decide)
        // A pick that is no option of the request is no pick: the words are a comment.
        #expect(controls(question, DeskDraft(text: "待って", optionKey: "zzz")).returnSends == .comment)
        // Without options, words answer the request: there is no comment to press.
        #expect(controls(try item(Teams.decisionID), DeskDraft(text: "yes")).returnSends == .decide)
    }

    @Test("a note of spaces is no note")
    func blankNote() throws {
        let question = try item(Teams.questionID)
        #expect(!controls(question, DeskDraft(text: " \n\u{3000}")).canComment)
    }

    @Test("a pick that is not one of the request's options does not enable deciding")
    func foreignPick() throws {
        #expect(!controls(try item(Teams.questionID), DeskDraft(optionKey: "zzz")).canDecide)
    }

    @Test("without options: words answer the request and there is no comment button")
    func withoutOptions() throws {
        let decision = try item(Teams.decisionID)
        #expect(!controls(decision).canDecide)
        let typed = controls(decision, DeskDraft(text: "yes"))
        #expect(typed.canDecide && !typed.showsComment && !typed.canComment)
    }

    @Test("the main button says the verb of the request, and with an option picked, which one")
    func label() throws {
        let question = try item(Teams.questionID)
        #expect(controls(question).decideLabel == "返信する")
        let picked = controls(question, DeskDraft(optionKey: "b"))
        #expect(picked.decideLabel == "「\(question.request.options[1].text)」で返信する")
        #expect(controls(try item(Teams.proposalID)).decideLabel == "決める")
        #expect(controls(try item(Teams.decisionID)).decideLabel == "決める")
        let proposal = try item(Teams.proposalID)
        let option = try #require(proposal.request.options.first)
        #expect(controls(proposal, DeskDraft(optionKey: option.key)).decideLabel == "「\(option.text)」で決める")
    }

    @Test("until this phone is added, the owner can read, pick and type, and cannot send")
    func deviceNotReady() throws {
        let question = try item(Teams.questionID)
        let draft = DeskDraft(text: "x", optionKey: "a")
        let waiting = controls(question, draft, ready: false)
        #expect(waiting.canPick)
        #expect(!waiting.canDecide && !waiting.canComment)
        #expect(waiting.showsComment)
        let words = controls(try item(Teams.decisionID), DeskDraft(text: "yes"), ready: false)
        #expect(!words.canDecide)
    }

    @Test("nothing can be pressed while sending, after sending, or on a request for someone else")
    func locked() throws {
        let question = try item(Teams.questionID)
        let draft = DeskDraft(text: "x", optionKey: "a")
        for locked in [controls(question, draft, sending: true)] {
            #expect(!locked.canPick && !locked.canDecide && !locked.canComment)
        }
        let others = Teams.team(addRequests: [Teams.request(to: "frontend")])
        let theirs = try item("r-20261124-120000-e5f6", in: others)
        let none = controls(theirs, DeskDraft(text: "x", optionKey: "yes"))
        #expect(!none.canPick && !none.canDecide && !none.canComment)
    }

    @Test("a box that chooses first shows the comment and the button to decide only once an option is chosen, and a request with no options has them at once")
    func choosesFirst() throws {
        let question = try item(Teams.questionID)
        #expect(!controls(question).showsWriting(choosesFirst: true))
        #expect(controls(question).showsWriting(choosesFirst: false), "a box that does not choose first has always shown them")
        #expect(controls(question, DeskDraft(optionKey: "a")).showsWriting(choosesFirst: true))
        #expect(!controls(question, DeskDraft(text: "待って")).showsWriting(choosesFirst: true), "words alone open nothing: the choice does")
        #expect(!controls(question, DeskDraft(optionKey: "zzz")).showsWriting(choosesFirst: true), "a pick that is not one of the options chooses nothing")
        #expect(controls(try item(Teams.decisionID)).showsWriting(choosesFirst: true))
    }

    @Test("a second press of the chosen option takes the choice back, and the box closes with it; the decision carries the comment written under the choice")
    func chooseAgain() throws {
        let question = try item(Teams.questionID)
        let chosen = DeskDraft(text: "条件つき", optionKey: "a")
        #expect(controls(question, chosen).showsWriting(choosesFirst: true))
        #expect(chosen.decision(for: question) == .choose(optionKey: "a", note: "条件つき"))
        #expect(DeskDraft(text: "待って").decision(for: question) == nil, "words with no choice are a comment, which the thread takes")
        #expect(DeskDraft(text: "待って").sentText == "待って")
        let taken = DeskDraft(text: "条件つき", optionKey: nil)
        #expect(!controls(question, taken).showsWriting(choosesFirst: true))
    }
}
