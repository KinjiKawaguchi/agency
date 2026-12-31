@testable import AgencyModel
import Foundation
import Testing

/// The member page shares words with the web's `unitPerson`, `orgUnits`, `unitParticipants` and `whoCard`. A word the web has that the page does not draw
/// yet is named here as not built, so that the slice that builds it takes it out of the list and compares it; a key that is in neither list fails, so that no web word is forgotten.
@Suite("The words of a member's page are the web's")
struct PersonPageWordsTieTests {
    private static func headerPairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.UnitPerson
        return [
            ("personHeader.back", ["App"], W.back("App")),
            ("personHeader.kinds.agent", [], W.kindAgent),
            ("personHeader.kinds.person", [], W.kindPerson),
        ]
    }

    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.UnitPerson
        return [
            ("notFound.title", [], W.notFoundTitle),
            ("notFound.text", [], W.notFoundText),
            ("now.title", [], W.Now.title),
            ("now.titleYou", [], W.Now.titleYou),
            ("now.unreadable", [], W.Now.unreadable),
            ("now.human", [], W.Now.human),
            ("now.teamFailed", [], W.Now.teamFailed),
            ("now.waiting.title", [], W.Now.Waiting.title),
            ("now.waiting.none", [], W.Now.Waiting.none),
            ("now.waiting.some", ["3", "App 2 件、Docs 1 件"], W.Now.Waiting.some(3, ["App 2 件", "Docs 1 件"])),
            ("now.waiting.team", ["App", "2"], W.Now.Waiting.team("App", 2)),
            ("now.waiting.inbox", [], W.Now.Waiting.inbox),
            ("now.waiting.unread", [], W.Now.Waiting.unread),
            ("now.waiting.partial", ["App 2 件、Docs 1 件"], W.Now.Waiting.partial(["App 2 件", "Docs 1 件"])),
            ("now.waiting.teamsUnread", ["App、Docs"], W.Now.Waiting.teamsUnread(["App", "Docs"])),
            ("permissions.title", [], W.Permissions.title), ("permissions.decides", [], W.Permissions.decides), ("permissions.signs", [], W.Permissions.signs),
            ("permissions.reads", [], W.Permissions.reads), ("permissions.orgChanges", [], W.Permissions.orgChanges), ("permissions.none", [], W.Permissions.none),
            ("permissions.holdsNoKey", [], W.Permissions.holdsNoKey), ("permissions.ownTeam", [], W.Permissions.ownTeam), ("permissions.addressedToThem", [], W.Permissions.addressedToThem),
            ("permissions.rootKeyHere", [], W.Permissions.rootKeyHere), ("permissions.line", ["決める", "なし"], W.Permissions.line("決める", "なし")),
            ("recent.title", [], W.Recent.title), ("recent.empty", [], W.Recent.empty), ("recent.noTeam", [], W.Recent.noTeam),
            ("recent.unread", ["App、Docs"], W.Recent.unread(["App", "Docs"])),
            ("where.title", [], W.Where.title),
            ("held.title", [], W.Held.title),
            ("held.empty", [], W.Held.empty),
            ("held.noProject", [], W.Held.noProject),
            ("held.backlog", ["3", "App"], W.Held.backlog(3, "App")),
            ("held.unnamed", [], W.Held.unnamed),
            ("held.unnamedMember", [], W.Held.unnamedMember),
            ("held.unread", ["App、Docs"], W.Held.unread(["App", "Docs"])),
        ]
    }

    /// `person` of the web's `unitParticipants`, and the one word of `unitState` the head says its time with.
    private static func participantPairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.UnitPerson.Participants
        return [
            ("person.states.needs-you", [], W.needsYou),
            ("person.states.waiting", [], W.waiting),
        ]
    }

    /// A person's place and remaining requests from `whoCard`, with the app's spaces around the count.
    private static func cardPairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.UnitPerson.Where
        return [
            ("main", [], W.main), ("also", [], W.also), ("head", [], W.head),
            ("moreRequests", [" 2 "], Ja.UnitPerson.Participants.moreRequests(2)),
        ]
    }

    /// Only the web shows the live mark, the other teams a member heads in the bar, and the Assigned tasks heading.
    private static let notBuilt: Set<String> = [
        "now.live",
        "head.alsoOne",
        "head.alsoMany",
        "held.assignedTitle",
    ]

    @Test("each word the member's page draws is the web's, read from the web's files")
    func same() throws {
        let person = try WebWords.named("unitPerson")
        let chart = try WebWords.named("orgUnits")
        let participants = try WebWords.named("unitParticipants")
        let card = try WebWords.named("whoCard")
        let differences = chart.mismatches(Self.headerPairs()) + person.mismatches(Self.pairs())
            + participants.mismatches(Self.participantPairs()) + card.mismatches(Self.cardPairs())
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the member's first pending request says whose reply it awaits and names the request")
    func firstPendingRequest() {
        let line = Ja.UnitPerson.Participants.waitingForAnswer("Which database?")
        #expect(line == "あなたの返事を待っています: 「Which database?」")
    }

    @Test("every word of the web's page is either compared here or named as not built: none is forgotten")
    func nothingForgotten() throws {
        let web = try WebWords.named("unitPerson")
        let chart = try WebWords.named("orgUnits")
        let header = Set(chart.entries.keys.filter { $0.hasPrefix("personHeader.") })
        #expect(header == Set(Self.headerPairs().map(\.key)))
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
