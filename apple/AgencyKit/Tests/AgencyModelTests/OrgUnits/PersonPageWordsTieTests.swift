@testable import AgencyModel
import Foundation
import Testing

/// The words of a member's page are the web's, letter for letter: each is read from `web/src/i18n/ja/unitPerson.ts` and `unitParticipants.ts`. A word the web has that the page does not draw
/// yet is named here as not built, so that the slice that builds it takes it out of the list and compares it; a key that is in neither list fails, so that no web word is forgotten.
@Suite("The words of a member's page are the web's")
struct PersonPageWordsTieTests {
    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.UnitPerson
        return [
            ("back", ["App"], W.back("App")),
            ("notFound.title", [], W.notFoundTitle),
            ("notFound.text", [], W.notFoundText),
            ("kinds.agent", [], W.kindAgent),
            ("kinds.person", [], W.kindPerson),
        ]
    }

    /// `person` of the web's `unitParticipants`, and the one word of `unitState` the head says its time with.
    private static func participantPairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.UnitPerson.Participants
        return [
            ("person.states.needs-you", [], W.needsYou),
            ("person.states.waiting", [], W.waiting),
            ("person.waitingForAnswer", ["Which database?"], W.waitingForAnswer("Which database?")),
            ("person.moreRequests", ["2"], W.moreRequests(2)),
        ]
    }

    /// What the web's page says that this app's page does not draw yet: the section of what they are doing now, their recent activity, the tasks they hold, their permissions and their places.
    private static let notBuilt: Set<String> = [
        "now.title", "now.titleYou", "now.live", "now.unreadable", "now.human", "now.teamFailed",
        "now.waiting.title", "now.waiting.none", "now.waiting.some", "now.waiting.team", "now.waiting.inbox", "now.waiting.unread", "now.waiting.partial", "now.waiting.teamsUnread",
        "recent.title", "recent.empty", "recent.noTeam", "recent.unread",
        "held.title", "held.empty", "held.noProject", "held.backlog", "held.unnamed", "held.unnamedMember", "held.unread",
        "permissions.title", "permissions.decides", "permissions.signs", "permissions.reads", "permissions.orgChanges", "permissions.none", "permissions.holdsNoKey",
        "permissions.ownTeam", "permissions.addressedToThem", "permissions.rootKeyHere", "permissions.line",
        "where.title", "where.main", "where.also", "where.head",
    ]

    @Test("each word the member's page draws is the web's, read from the web's files")
    func same() throws {
        let person = try WebWords.named("unitPerson")
        let differences = person.mismatches(Self.pairs()) + (try WebWords.named("unitParticipants")).mismatches(Self.participantPairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("every word of the web's page is either compared here or named as not built: none is forgotten")
    func nothingForgotten() throws {
        let web = try WebWords.named("unitPerson")
        let compared = Set(Self.pairs().map(\.key))
        let unaccounted = Set(web.entries.keys).subtracting(compared).subtracting(Self.notBuilt)
        #expect(unaccounted.isEmpty, Comment(rawValue: "the web has words the page neither compares nor lists as not built: \(unaccounted.sorted())"))
        let stale = Self.notBuilt.subtracting(web.entries.keys)
        #expect(stale.isEmpty, Comment(rawValue: "listed as not built, and the web has no such word: \(stale.sorted())"))
    }

    @Test("the line beside the kind is the kind, the word of the state, and the time the team gave when there is one")
    func headLine() throws {
        let web = try WebWords.named("unitState")
        #expect(web.text("agents.since", "14:03") == "14:03 から")
        let at = Date(timeIntervalSince1970: 1_796_000_000)
        let working = Ja.UnitPerson.headLine(kind: Ja.UnitPerson.kindAgent, head: MemberPage.Head(word: .working, since: at))
        #expect(working == "エージェント · 作業中 \(JaFormat.clock(at)) から")
        #expect(Ja.UnitPerson.headLine(kind: Ja.UnitPerson.kindPerson, head: MemberPage.Head(word: .needsYou, since: nil)) == "人 · あなたの返信待ち")
        #expect(Ja.UnitPerson.headLine(kind: Ja.UnitPerson.kindPerson, head: MemberPage.Head(word: .waiting, since: nil)) == "人 · 待ち")
        #expect(Ja.UnitPerson.headLine(kind: Ja.UnitPerson.kindAgent, head: nil) == "エージェント")
        let talk = try WebWords.named("talk")
        #expect(Ja.UnitPerson.word(.working) == talk.text("states.working"))
        #expect(Ja.UnitPerson.word(.idle) == talk.text("states.idle"))
        #expect(Ja.UnitPerson.word(.away) == talk.text("states.away"))
    }
}
