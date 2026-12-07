@testable import AgencyAPI
import Foundation
import Testing

/// The fields of a team's view and of the boards that name work (a reference, whom it is held by, its epic, how a forecast was made, what a person holds), and of an aim reading, come
/// from a team's runtime and travel between nodes. They are shown without the characters that can reorder a line or break it, as every other text of the node is; what the app tells
/// items apart by or finds a person by is the twin that is as the runtime wrote it.
@Suite("Work fields on the wire are shown without hidden characters")
struct ShownWorkFieldsTests {
    private func read<T: Decodable>(_ type: T.Type, _ json: String) throws -> T { try JSONDecoder().decode(T.self, from: Data(json.utf8)) }

    @Test("a work item, its forecast and what a person holds")
    func work() throws {
        let item = try read(
            WorkItem.self,
            #"{"ref":"app#1‮21#ppa","title":"Ship","status":"inProgress","assignee":"no‮body","epic":"app#​9","eta":{"p50":"2026-11-25T03:00:00Z","p80":"2026-11-25T09:00:00Z","basis":"8 items\nApproved","isOverBudget":true}}"#
        )
        #expect(item.ref == "app#1?21#ppa" && item.assignee == "no?body" && item.epic == "app#?9" && item.eta?.basis == "8 items?Approved")
        #expect(item.rawRef == "app#1\u{202E}21#ppa" && item.rawAssignee == "no\u{202E}body", "what items are told apart and found by is as it was written")
        let person = try read(PersonStatus.self, #"{"id":"p","label":"P","kind":"agent","role":"member","state":"idle","status":"","holding":["a‮b","c\nd"]}"#)
        #expect(person.holding == ["a?b", "c?d"])
    }

    @Test("an epic of a team's view and a work item with no assignee or epic")
    func epic() throws {
        let epic = try read(
            EpicForecast.self,
            #"{"ref":"app#‮9","title":"E","total":1,"done":0,"doing":0,"remainingPoints":0,"blocked":[],"basis":"no\nthroughput"}"#
        )
        #expect(epic.ref == "app#?9" && epic.rawRef == "app#\u{202E}9" && epic.basis == "no?throughput")
        let bare = try read(WorkItem.self, #"{"ref":"a#1","title":"T","status":"next"}"#)
        #expect(bare.assignee == nil && bare.rawAssignee == nil && bare.epic == nil)
    }

    @Test("a ticket's reference and the repository of its pull request, and a reading's epic and overlapping epics")
    func tickets() throws {
        let ticket = try read(Ticket.self, #"{"ref":"app#1‮2","title":"T","status":"next","pullRequests":[{"repo":"o/r‮","number":3,"title":"P"}]}"#)
        #expect(ticket.ref == "app#1?2" && ticket.rawRef == "app#1\u{202E}2" && ticket.id == ticket.rawRef && ticket.pullRequests[0].repo == "o/r?")
        let reading = try read(AimReading.self, #"{"team":"app","epic":"e‮1","kpi":"k","state":"ready","overlapping":["x‮1","y\n2"]}"#)
        #expect(reading.epic == "e?1" && reading.overlapping == ["x?1", "y?2"])
    }

    @Test("what was chosen in a message of a request's thread, and the repository of a pull request without a team")
    func choice() throws {
        let message = try read(ThreadMessage.self, #"{"from":"lead","text":"ok","choice":"Include‮ them","at":"2026-11-24T12:00:00Z"}"#)
        #expect(message.choice == "Include? them")
        let none = try read(ThreadMessage.self, #"{"from":"lead","text":"ok","at":"2026-11-24T12:00:00Z"}"#)
        #expect(none.choice == nil)
    }
}
