@testable import AgencyAPI
import Foundation
import Testing

/// What moved in a team (`GET /api/orgs/<org>/teams/<team>/activity`): read as the web reads it, with an event the app does not know or one that is malformed left out and the rest kept.
@Suite("The activity of a team")
struct ActivityWireTests {
    private func decode(events: [String], truncated: Bool = false) throws -> Activity {
        let json = #"{"org":"acme","team":"app","generatedAt":"2026-11-24T12:05:00Z","events":["# + events.joined(separator: ",") + #"],"truncated":"# + (truncated ? "true" : "false") + "}"
        return try JSONDecoder().decode(Activity.self, from: Data(json.utf8))
    }

    @Test("the shared sample is read: every kind of event, oldest first, with what each says")
    func sample() throws {
        let answer = try JSONDecoder().decode(Activity.self, from: Fixtures.sample("activity"))
        #expect(answer.org == "acme" && answer.team == "app" && answer.isTruncated == false)
        #expect(answer.events.map(\.id) == ["b-0000000000a1", "b-0000000000a2", "m-0000000000b1", "b-0000000000a3", "b-0000000000a4", "m-0000000000b2"])
        #expect(answer.events[0].kind == .itemAdded(ref: "app#30", title: "Add a login page", assignee: nil, epic: "app#10"))
        #expect(answer.events[1].kind == .statusChanged(ref: "app#12", title: "Store sessions in the database", from: .inProgress, to: .release, epic: "app#10"))
        #expect(answer.events[2].kind == .message(from: "backend", to: "reviewer", summary: "Please review the session store"))
        #expect(answer.events[3].kind == .prOpened(ref: "app#31", title: "Store sessions in the database", by: "backend", issue: "app#12", epic: "app#10"))
        #expect(answer.events[4].kind == .prMerged(ref: "app#31", title: "Store sessions in the database", by: "backend", issue: "app#12", epic: "app#10", leadSeconds: 1800))
        #expect(answer.events[5].kind == .message(from: "reviewer", to: "backend", summary: ""), "a sender that gave no label has an empty summary")
    }

    @Test("the answer the node recorded is read")
    func recorded() throws {
        let answer = try JSONDecoder().decode(Activity.self, from: Fixtures.data("activity"))
        #expect(!answer.org.isEmpty && !answer.team.isEmpty)
    }

    @Test("a kind the app does not know, an event with no id, a malformed time and a state it does not know are left out, and the rest stay")
    func tolerant() throws {
        let answer = try decode(events: [
            #"{"id":"e-1","at":"2026-11-24T11:00:00Z","kind":"itemAdded","ref":"app#1","title":"One"}"#,
            #"{"id":"e-2","at":"2026-11-24T11:01:00Z","kind":"somethingNew","ref":"app#1"}"#,
            #"{"id":"","at":"2026-11-24T11:02:00Z","kind":"itemAdded","ref":"app#2","title":"No id"}"#,
            #"{"id":"e-4","at":"yesterday","kind":"itemAdded","ref":"app#3","title":"Bad time"}"#,
            #"{"id":"e-5","at":"2026-11-24T11:05:00Z","kind":"statusChanged","ref":"app#1","title":"One","from":"backlog","to":"somewhere"}"#,
            #"{"id":"e-6","at":"2026-11-24T11:06:00Z","kind":"itemAdded","title":"No ref"}"#,
            #"{"id":"e-7","at":"2026-11-24T11:07:00Z","kind":"statusChanged","ref":"app#1","title":"One","from":"backlog","to":"next"}"#,
        ])
        #expect(answer.events.map(\.id) == ["e-1", "e-7"])
    }

    @Test("an optional text the node left empty is no text, and a lead time below zero is none")
    func emptyAndNegative() throws {
        let answer = try decode(events: [
            #"{"id":"e-1","at":"2026-11-24T11:00:00Z","kind":"prMerged","ref":"app#9","title":"Merge","by":"","issue":"","epic":"","leadSeconds":-5}"#,
            #"{"id":"e-2","at":"2026-11-24T11:01:00Z","kind":"itemAdded","ref":"app#2","title":"Add","assignee":""}"#,
        ])
        #expect(answer.events[0].kind == .prMerged(ref: "app#9", title: "Merge", by: nil, issue: nil, epic: nil, leadSeconds: nil))
        #expect(answer.events[1].kind == .itemAdded(ref: "app#2", title: "Add", assignee: nil, epic: nil))
    }

    @Test("the events are oldest first whatever order they came in, and events at one time keep the order given; a cut list says so")
    func order() throws {
        let answer = try decode(events: [
            #"{"id":"b","at":"2026-11-24T11:10:00Z","kind":"itemAdded","ref":"app#2","title":"Second"}"#,
            #"{"id":"a","at":"2026-11-24T11:00:00Z","kind":"itemAdded","ref":"app#1","title":"First"}"#,
            #"{"id":"c","at":"2026-11-24T11:10:00Z","kind":"itemAdded","ref":"app#3","title":"Third"}"#,
        ], truncated: true)
        #expect(answer.events.map(\.id) == ["a", "b", "c"] && answer.isTruncated)
    }

    @Test("a title and a name are shown without what reorders them, and a summary is cut at 120 characters")
    func shown() throws {
        let long = String(repeating: "x", count: 150)
        let answer = try decode(events: [
            "{\"id\":\"e-1\",\"at\":\"2026-11-24T11:00:00Z\",\"kind\":\"itemAdded\",\"ref\":\"app#1\",\"title\":\"Add \\u202Eevil\"}",
            #"{"id":"e-2","at":"2026-11-24T11:01:00Z","kind":"message","from":"a","to":"b","summary":"\#(long)"}"#,
        ])
        guard case .itemAdded(_, let title, _, _) = answer.events[0].kind else { Issue.record("not an item added"); return }
        #expect(!title.contains("\u{202E}"))
        guard case .message(_, _, let summary) = answer.events[1].kind else { Issue.record("not a message"); return }
        #expect(summary.count == 120)
    }
}
