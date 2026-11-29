import Foundation
import Testing
@testable import AgencyAPI

@Suite("The target a message to a participant names")
struct PersonTalkTargetTests {
    private func person(kind: String, talkWith: String?) throws -> PersonStatus {
        let field = talkWith.map { #","talkWith":"\#($0)""# } ?? ""
        let json = #"{"id":"p","label":"P","kind":"\#(kind)","role":"member","state":"idle","status":"","holding":[]\#(field)}"#
        return try JSONDecoder().decode(PersonStatus.self, from: Data(json.utf8))
    }

    @Test("an agent's `talkWith` that fits the rule is offered")
    func offered() throws {
        #expect(try person(kind: "agent", talkWith: "swe-1").talkTarget == "swe-1")
    }

    @Test("a human's, one that breaks the rule, and none are not offered, and the runtime's value is never repaired")
    func notOffered() throws {
        #expect(try person(kind: "human", talkWith: "swe-1").talkTarget == nil)
        #expect(try person(kind: "agent", talkWith: "../x").talkTarget == nil)
        #expect(try person(kind: "agent", talkWith: "a b").talkTarget == nil)
        #expect(try person(kind: "agent", talkWith: ".hidden").talkTarget == nil)
        #expect(try person(kind: "agent", talkWith: nil).talkTarget == nil)
        #expect(try person(kind: "agent", talkWith: "swe-1").talkWith == "swe-1", "what the runtime gave is kept as it is")
    }
}
