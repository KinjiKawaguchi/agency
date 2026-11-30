import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The inbox's search and filters")
struct InboxQueryTests {
    private func request(
        _ id: String, _ title: String, context: String = "", from: String = "lead", thread: [(who: String, text: String)] = []
    ) -> [String: Any] {
        [
            "id": id, "kind": "proposal", "title": title, "context": context, "from": from, "createdAt": "2026-11-24T12:00:00Z", "blocks": [],
            "options": [], "answerWith": ["kind": "answer", "target": id],
            "thread": thread.map { ["from": $0.who, "text": $0.text, "at": "2026-11-24T13:00:00Z"] },
        ]
    }

    /// Three requests of the team acme/app, all the owner's: one with the words in its title, one in its body, one only in a post of its thread.
    private func items() -> [DeskItem] {
        let ids = ["a", "b", "c"]
        let team = Teams.team(mine: ids, addRequests: [
            request("a", "Raise the sampling rate", thread: [("lead", "The sampling rate is ten now.")]),
            request("b", "Pick a date", context: "The release needs a sampling plan first.", from: "backend"),
            request("c", "Choose the format", thread: [("owner", "Is the Sampling rate fixed?"), ("lead", "Yes, the rate stays at ten percent.")]),
        ])
        return Desk.openItems([team]).filter { ids.contains($0.request.id) }
    }

    private func titles(_ query: InboxQuery, in items: [DeskItem]) -> [String] {
        InboxList(items: items, query: query).sections.flatMap(\.items).map(\.request.title).sorted()
    }

    @Test("words are found in the title, the body and the posts, whatever the case")
    func words() {
        let all = items()
        #expect(titles(InboxQuery(text: "SAMPLING"), in: all) == ["Choose the format", "Pick a date", "Raise the sampling rate"])
        #expect(titles(InboxQuery(text: "ten percent"), in: all) == ["Choose the format"])
        #expect(titles(InboxQuery(text: "needs a sampling plan"), in: all) == ["Pick a date"])
        #expect(titles(InboxQuery(text: "nothing like this"), in: all) == [])
        #expect(titles(InboxQuery(text: "   "), in: all).count == 3, "spaces alone are no words")
    }

    @Test("the org, the team and the drafter are searched too, and full-width letters match half-width ones")
    func where_() {
        let all = items()
        #expect(titles(InboxQuery(text: "backend"), in: all) == ["Pick a date"], "the drafter")
        #expect(titles(InboxQuery(text: "acme"), in: all).count == 3, "the org")
        #expect(titles(InboxQuery(text: "ＳＡＭＰＬＩＮＧ"), in: all).count == 3)
    }

    @Test("an org as a whole or one team narrows, several at once, and a place that is not the request's takes it out")
    func places() {
        let all = items()
        #expect(titles(InboxQuery(places: [InboxPlace(org: "acme")]), in: all).count == 3)
        #expect(titles(InboxQuery(places: [InboxPlace(org: "acme", team: "app")]), in: all).count == 3)
        #expect(titles(InboxQuery(places: [InboxPlace(org: "acme", team: "other")]), in: all).isEmpty)
        #expect(titles(InboxQuery(places: [InboxPlace(org: "harbor")]), in: all).isEmpty)
        #expect(titles(InboxQuery(places: [InboxPlace(org: "harbor"), InboxPlace(org: "acme", team: "app")]), in: all).count == 3)
    }

    @Test("drafters narrow, several at once, and every kind of condition has to hold")
    func drafters() {
        let all = items()
        #expect(titles(InboxQuery(drafters: ["Backend"]), in: all) == ["Pick a date"])
        #expect(titles(InboxQuery(drafters: ["Backend", "Lead"]), in: all).count == 3)
        #expect(titles(InboxQuery(text: "sampling", drafters: ["Backend"]), in: all) == ["Pick a date"])
        #expect(titles(InboxQuery(text: "ten percent", drafters: ["Backend"]), in: all).isEmpty)
    }

    @Test("a hit names the newest post that holds the words, cut around them, and none when the title holds them")
    func hits() throws {
        let all = items()
        let byTitle = try #require(all.first { $0.request.id == "a" })
        #expect(InboxHit(of: byTitle, words: "sampling") == nil, "the card marks the title")
        let inThread = try #require(all.first { $0.request.id == "c" })
        let hit = try #require(InboxHit(of: inThread, words: "ten percent"))
        #expect(hit.who == "Lead" && hit.excerpt == "…rate stays at ten percent.")
        let inBody = try #require(all.first { $0.request.id == "b" })
        #expect(InboxHit(of: inBody, words: "plan")?.who == "Backend")
        #expect(InboxHit(of: inThread, words: "nothing like this") == nil)
        let newest = InboxHit(of: inThread, words: "rate")
        #expect(newest?.who == "Lead", "the newest post that holds them comes first")
    }

    @Test("a long post is cut around the words, with dots where it was cut")
    func excerpt() {
        let long = String(repeating: "a", count: 40) + " TARGET " + String(repeating: "b", count: 80)
        let cut = InboxHit.excerpt(of: long, around: "target")
        #expect(cut.hasPrefix("…") && cut.hasSuffix("…") && cut.contains("TARGET"))
        #expect(cut.count <= InboxHit.length + 2)
        #expect(InboxHit.excerpt(of: "TARGET at the start", around: "target") == "TARGET at the start")
    }

    @Test("words longer than the usual cut are shown whole, with some of what follows them")
    func longWords() {
        let words = String(repeating: "w", count: 60)
        let text = "before " + words + " and after it comes a long tail of other words that goes on"
        let cut = InboxHit.excerpt(of: text, around: words)
        #expect(cut.contains(words) && cut.hasSuffix("…"))
    }

    @Test("the conditions are read in order, and one is taken off alone or all together")
    func conditions() {
        var query = InboxQuery(text: " plan ", places: [InboxPlace(org: "acme", team: "app"), InboxPlace(org: "acme")], drafters: ["Lead"])
        #expect(query.conditions == [.text("plan"), .place(InboxPlace(org: "acme")), .place(InboxPlace(org: "acme", team: "app")), .drafter("Lead")])
        #expect(query.chosenCount == 3 && query.isActive)
        query.drop(.text("plan"))
        #expect(!query.isSearching && query.chosenCount == 3)
        query.drop(.place(InboxPlace(org: "acme")))
        query.drop(.drafter("Lead"))
        #expect(query.conditions == [.place(InboxPlace(org: "acme", team: "app"))])
        query.toggle(InboxPlace(org: "acme", team: "app"))
        #expect(!query.isActive)
        query.toggle(drafter: "Lead")
        #expect(query.drafters == ["Lead"])
    }

    @Test("the list counts what the conditions leave and what there is in all, and says it is narrowed")
    func counts() {
        let all = items()
        let list = InboxList(items: all, query: InboxQuery(text: "ten percent"))
        #expect(list.matchCount == 1 && list.totalCount == 3 && list.isNarrowed)
        let nothing = InboxList(items: all, query: InboxQuery(text: "nothing like this"))
        #expect(nothing.isEmpty && nothing.matchCount == 0 && nothing.isNarrowed)
        #expect(!InboxList(items: all).isNarrowed)
    }

    @Test("a change to sign is matched by its words and its org, and no team or drafter can say it is theirs")
    func signatures() {
        let change = RootChangeNotice.Item(id: "c1", what: "add member carol", org: "Acme Inc", orgID: "acme", receivedAt: nil)
        func shown(_ query: InboxQuery) -> Int { InboxList(items: [], signatures: [change], query: query).matchCount }
        #expect(shown(InboxQuery()) == 1 && shown(InboxQuery(text: "CAROL")) == 1 && shown(InboxQuery(text: "acme")) == 1)
        #expect(shown(InboxQuery(text: "dave")) == 0)
        #expect(shown(InboxQuery(places: [InboxPlace(org: "acme")])) == 1)
        #expect(shown(InboxQuery(places: [InboxPlace(org: "harbor")])) == 0)
        #expect(shown(InboxQuery(places: [InboxPlace(org: "acme", team: "app")])) == 0)
        #expect(shown(InboxQuery(drafters: ["Lead"])) == 0)
        // Places are any one of them: a team of another org beside the org as a whole leaves the change shown.
        #expect(shown(InboxQuery(places: [InboxPlace(org: "acme"), InboxPlace(org: "harbor", team: "app")])) == 1)
        #expect(shown(InboxQuery(places: [InboxPlace(org: "harbor"), InboxPlace(org: "acme", team: "app")])) == 0, "a team of its org is not the org as a whole")
    }

    @Test("the decisions made lately are narrowed by the same words and places, and by no drafter, which they do not know")
    func recent() throws {
        let entry = try JSONDecoder().decode(DecisionEntry.self, from: Data(#"""
        {"id":"d1","org":"acme","team":"app","kind":"answer","target":"r1","title":"Pick a date","text":"","choice":"yes","choiceLabel":"12/10",
         "decidedAt":"2026-11-24T12:00:00Z","state":{"kind":"applied"}}
        """#.utf8))
        #expect(InboxQuery().matches(entry) && InboxQuery(text: "DATE").matches(entry) && InboxQuery(text: "12/10").matches(entry))
        #expect(!InboxQuery(text: "format").matches(entry))
        #expect(InboxQuery(places: [InboxPlace(org: "acme")]).matches(entry) && !InboxQuery(places: [InboxPlace(org: "harbor")]).matches(entry))
        #expect(!InboxQuery(drafters: ["Lead"]).matches(entry))
    }
}
