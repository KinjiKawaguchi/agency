@testable import AgencyAPI
import Foundation
import Testing

@Suite("The timelines answer")
struct TimelinesWireTests {
    private func read(_ json: String) throws -> Timelines { try JSONDecoder().decode(Timelines.self, from: Data(json.utf8)) }

    private static let step = #""id":"s1","state":"doing","isWithheld":false,"changedAt":"2026-11-24T11:00:00Z","isUnchanged":false,"spans":[],"steps":[]"#

    /// An answer whose agents are the JSON given.
    private func answer(agents: String) -> String {
        #"{"org":"acme","team":"app","generatedAt":"2026-11-24T12:00:00Z","since":"2026-11-23T12:00:00Z","agents":[\#(agents)]}"#
    }

    private func agent(_ name: String = "builder", steps: String = "[]", runs: String = "[]", requests: String = "[]", isUnreadable: Bool = false) -> String {
        #"{"name":"\#(name)","steps":\#(steps),"runs":\#(runs),"requests":\#(requests),"isUnreadable":\#(isUnreadable)}"#
    }

    /// One step, with `replaced` in place of the fields of the same names.
    private func stepJSON(replacing field: String, with replaced: String) -> String {
        "{\(Self.step.replacingOccurrences(of: field, with: replaced))}"
    }

    @Test("the node's answer is read whole")
    func whole() throws {
        let answer = try JSONDecoder().decode(Timelines.self, from: Fixtures.sample("timelines"))
        let builder = try #require(answer.agents.first)
        #expect(answer.org == "acme" && answer.team == "app" && builder.name == "builder" && !builder.isUnreadable)
        #expect(builder.steps.map(\.state) == [.done, .paused, .dropped, .todo])
        #expect(builder.steps.map(\.title) == ["Read the receiver", "Skip repeated events", "Write the resend test", nil])
        #expect(builder.steps.map(\.isWithheld) == [false, false, false, true])
        #expect(builder.steps.dropFirst().first?.steps.map(\.id) == ["0a1b2c3d.t2-1"])
        #expect(builder.steps.dropFirst().first?.spans.count == 4)
        #expect(builder.runs.map(\.step) == ["0a1b2c3d.t2-1", nil])
        #expect(builder.requests == [StepRequest(id: "r-20261124-111400-a1b2", step: "0a1b2c3d.t2-1")])
    }

    @Test(
        "an agent with a step that cannot be read is unreadable, with none of its plan",
        arguments: [
            (#""state":"doing""#, #""state":"sleeping""#), (#""id":"s1""#, #""id":"""#), (#""changedAt":"2026-11-24T11:00:00Z""#, #""changedAt":"soon""#),
            (#""isWithheld":false,"#, ""), (#""spans":[]"#, #""spans":[{"state":"doing"}]"#), (#""steps":[]"#, #""line":7,"steps":[]"#),
            (#""steps":[]"#, #""line":null,"steps":[]"#), (#","steps":[]"#, ""),
        ])
    func badStep(field: String, replaced: String) throws {
        let got = try read(answer(agents: agent(steps: "[\(stepJSON(replacing: field, with: replaced))]")))
        #expect(got.agents == [AgentTimeline(name: "builder", isUnreadable: true)])
    }

    @Test("an agent with a run or a request that cannot be read is unreadable, and the others are still read")
    func badRunAndRequest() throws {
        let agents = [agent("a", runs: #"[{"id":"r1"}]"#), agent("b", requests: #"[{"id":"r-1"}]"#), agent("c", steps: "[{\(Self.step)}]")]
        let got = try read(answer(agents: agents.joined(separator: ",")))
        #expect(got.agents.map(\.isUnreadable) == [true, true, false])
        #expect(got.agents.last?.steps.count == 1)
    }

    @Test("a span has the end the node gave, and none while it goes on")
    func spanEnds() throws {
        let spans = #""spans":[{"state":"doing","from":"2026-11-24T10:00:00Z","to":"2026-11-24T11:00:00Z"},{"state":"waiting","from":"2026-11-24T11:00:00Z"}]"#
        let got = try read(answer(agents: agent(steps: "[\(stepJSON(replacing: #""spans":[]"#, with: spans))]")))
        let found = try #require(got.agents.first?.steps.first?.spans)
        #expect(found.map(\.state) == [.doing, .waiting])
        #expect(found.first?.to == found.last?.from && found.first?.to != found.first?.from)
        #expect(found.last?.to == nil)
    }

    @Test("nothing of an agent the node calls unreadable is kept")
    func calledUnreadable() throws {
        let got = try read(answer(agents: agent(steps: "[{\(Self.step)}]", isUnreadable: true)))
        #expect(got.agents.first?.steps == [])
    }

    @Test("an answer with an agent of no name, or without its times, is refused", arguments: [#""name":"builder""#, #""since":"2026-11-23T12:00:00Z","#, #""org":"acme","#])
    func refused(field: String) {
        let json = answer(agents: agent()).replacingOccurrences(of: field, with: field.hasPrefix(#""name""#) ? #""name":"""# : "")
        #expect(throws: DecodingError.self) { try read(json) }
    }

    @Test("a plan nested past the reader's depth is unreadable, and one at it is read", arguments: [(AgentTimeline.mostDepth, false), (AgentTimeline.mostDepth + 1, true)])
    func depth(steps: Int, isUnreadable: Bool) throws {
        let nested = (1..<steps).reduce("{\(Self.step)}") { inner, _ in stepJSON(replacing: #""steps":[]"#, with: #""steps":[\#(inner)]"#) }
        #expect(try read(answer(agents: agent(steps: "[\(nested)]"))).agents.first?.isUnreadable == isUnreadable)
    }

    @Test("the words of a step and a run, and an agent's name, are shown without the characters that hide or reorder text")
    func shown() throws {
        let step = stepJSON(replacing: #""steps":[]"#, with: #""title":"a\u202Eb","ref":"app\u202E#1","line":"c\u200Bd","steps":[]"#)
        let run = #"[{"id":"r1","text":"e\u202Ef","from":"2026-11-24T11:00:00Z"}]"#
        let got = try read(answer(agents: agent(#"bui\u202Elder"#, steps: "[\(step)]", runs: run)))
        let builder = try #require(got.agents.first)
        #expect(builder.name == "bui?lder" && builder.$name == "bui\u{202E}lder")
        #expect(builder.steps.first?.title == "a?b" && builder.steps.first?.ref == "app?#1" && builder.steps.first?.line == "c?d")
        #expect(builder.runs.first?.text == "e?f")
    }
}
