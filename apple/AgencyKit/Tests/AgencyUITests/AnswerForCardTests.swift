#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import Foundation
import Testing
@testable import AgencyUI

@MainActor
@Suite("A card of the inbox for a seat or an external party")
struct AnswerForCardTests {
    private let seat = UIFixtures.request(id: "r-seat", title: "Pay the invoice?")

    private func item(_ label: String?) -> DeskItem {
        let team = UIFixtures.team(extra: [seat], mine: ["r-seat"], relayedFor: label.map { ["r-seat": $0] })
        return UIFixtures.item("r-seat", in: team)
    }

    @Test("the card has a line of its own for whom the viewer answers for, and the line of who drafted it, which is cut after three lines, holds none of it")
    func line() {
        #expect(InboxCardWords.answerLine(of: item("Dan (tax)")) == "Dan (tax) の代理回答")
        #expect(!InboxCardWords.line(of: item("Dan (tax)")).contains("Dan"))
        #expect(!InboxCardWords.line(of: item("Dan (tax)")).contains("の代理回答"))
    }

    @Test("no line without a label, with an empty one, or with only spaces; the spaces around a label are not shown")
    func absent() {
        #expect(InboxCardWords.answerLine(of: item(nil)) == nil)
        #expect(InboxCardWords.answerLine(of: item("")) == nil)
        #expect(InboxCardWords.answerLine(of: item("   ")) == nil)
        #expect(InboxCardWords.answerLine(of: item(" \n\t ")) == "?? の代理回答", "control characters are shown as ?, so the label is not empty")
        #expect(InboxCardWords.answerLine(of: item("  Dan (tax) ")) == "Dan (tax) の代理回答")
    }

    @Test("a seat's request of a team on another node, for a reader the team does not name, has its line too")
    func remoteTeam() {
        let replica: [String: Any] = ["kind": "replica", "fetchedAt": "2026-11-26T09:00:00Z", "triedAt": "2026-11-26T09:00:30Z"]
        let team = UIFixtures.team(extra: [seat], mine: ["r-seat"], relayedFor: ["r-seat": "Dan (tax)"], viewer: nil, source: replica)
        #expect(InboxCardWords.answerLine(of: UIFixtures.item("r-seat", in: team)) == "Dan (tax) の代理回答")
    }

    @Test("a label that looks like markup or has no break is shown as the text it is, whole")
    func oddLabel() {
        let odd = "<b>Dan</b> **x** " + String(repeating: "x", count: 70)
        #expect(InboxCardWords.answerLine(of: item(odd)) == "\(odd) の代理回答")
    }
}
#endif
