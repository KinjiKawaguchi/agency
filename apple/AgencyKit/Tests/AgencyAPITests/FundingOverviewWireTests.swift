import Foundation
import Testing
@testable import AgencyAPI

@Suite("The funding of every node, as the owner's node gives it")
struct FundingOverviewWireTests {
    private func decode(_ json: String) throws -> OrgFunding {
        try JSONDecoder().decode(OrgFunding.self, from: Data(json.utf8))
    }

    private func overview(_ nodes: String, thresholds: String = "[]") -> String { #"{"funding":{"nodes":[\#(nodes)]},"thresholds":\#(thresholds)}"# }

    private func node(_ origin: String = "https://alice.example", home: Bool = true, state: String = #""state":"read","sources":[]"#) -> String {
        #"{"node":{"origin":"\#(origin)","label":"alice"},"isHome":\#(home),\#(state)}"#
    }

    private func source(_ id: String = "max", fields: String = #""kind":"subscription","windows":[]"#, same: String = "[]") -> String {
        #"{"id":"\#(id)","label":"Max",\#(fields),"sameAs":\#(same)}"#
    }

    @Test("the node's own sample is read as it is: the home node, its source with the weekly window, and its threshold")
    func sample() throws {
        let answer = try JSONDecoder().decode(OrgFunding.self, from: Fixtures.sample("progress"))
        let home = try #require(answer.funding.nodes.first)
        #expect(home.isHome && home.origin == "https://alice.example" && home.label == "alice")
        guard case .read(let sources) = home.state else { Issue.record("not read"); return }
        #expect(sources.map(\.id) == ["max"] && sources[0].kind == .subscription && sources[0].windows.map(\.utilization) == [62])
        #expect(answer.thresholds == [SourceThreshold(source: "max", sevenDayThreshold: 80)])
    }

    @Test("each state of a node is read as it is told, with the words the home node gives")
    func states() throws {
        let answer = try decode(overview([
            node(),
            node("https://b.example", home: false, state: #""state":"notShown""#),
            node("https://c.example", home: false, state: #""state":"notOffered","release":"0.7.0""#),
            node("https://d.example", home: false, state: #""state":"unreachable","reason":"no answer""#),
        ].joined(separator: ",")))
        #expect(answer.funding.nodes.map(\.state) == [.read(sources: []), .notShown, .notOffered(release: "0.7.0"), .unreachable(reason: "no answer")])
        #expect(answer.funding.nodes.map(\.isHome) == [true, false, false, false])
    }

    @Test("the same subscription is the node's word, kept as it is told")
    func sameAs() throws {
        let answer = try decode(overview(node(state: #""state":"read","sources":[\#(source(same: #"[{"origin":"https://b.example","source":"pro"}]"#))]"#)))
        guard case .read(let sources) = answer.funding.nodes[0].state else { Issue.record("not read"); return }
        #expect(sources[0].sameAs == [FundingSource.Same(origin: "https://b.example", source: "pro")])
    }

    @Test("an answer that contradicts itself is refused, never drawn", arguments: [
        // no home node, two home nodes, a node twice
        #"{"funding":{"nodes":[{"node":{"origin":"https://a.example","label":"a"},"isHome":false,"state":"notShown"}]},"thresholds":[]}"#,
        #"{"funding":{"nodes":[{"node":{"origin":"https://a.example","label":"a"},"isHome":true,"state":"notShown"},{"node":{"origin":"https://b.example","label":"b"},"isHome":true,"state":"notShown"}]},"thresholds":[]}"#,
        #"{"funding":{"nodes":[{"node":{"origin":"https://a.example","label":"a"},"isHome":true,"state":"notShown"},{"node":{"origin":"https://a.example","label":"b"},"isHome":false,"state":"notShown"}]},"thresholds":[]}"#,
        // a state this app does not know, a node without its words
        #"{"funding":{"nodes":[{"node":{"origin":"https://a.example","label":"a"},"isHome":true,"state":"asleep"}]},"thresholds":[]}"#,
        #"{"funding":{"nodes":[{"node":{"origin":"https://a.example","label":"a"},"isHome":true,"state":"notOffered","release":""}]},"thresholds":[]}"#,
        #"{"funding":{"nodes":[{"node":{"origin":"","label":"a"},"isHome":true,"state":"notShown"}]},"thresholds":[]}"#,
    ])
    func refusedNodes(json: String) {
        #expect(throws: DecodingError.self) { try decode(json) }
    }

    @Test("a source or a window this app cannot read is refused, never drawn", arguments: [
        #""kind":"coupon","windows":[]"#,
        #""kind":"subscription","windows":[{"name":"sevenDay","lengthHours":24,"utilization":5,"resetsAt":"2026-11-27T00:00:00Z"}]"#,
        #""kind":"subscription","windows":[{"name":"fiveHour","lengthHours":168,"utilization":5,"resetsAt":"2026-11-27T00:00:00Z"}]"#,
        #""kind":"subscription","windows":[{"name":"monthly","lengthHours":720,"utilization":5,"resetsAt":"2026-11-27T00:00:00Z"}]"#,
        #""kind":"subscription","windows":[{"name":"sevenDay","lengthHours":168,"utilization":1001,"resetsAt":"2026-11-27T00:00:00Z"}]"#,
        #""kind":"subscription","windows":[{"name":"sevenDay","lengthHours":168,"utilization":-1,"resetsAt":"2026-11-27T00:00:00Z"}]"#,
        #""kind":"subscription","windows":[{"name":"sevenDay","lengthHours":168,"utilization":5,"resetsAt":"2026-11-27T00:00:00Z"},{"name":"sevenDay","lengthHours":168,"utilization":6,"resetsAt":"2026-11-27T00:00:00Z"}]"#,
    ])
    func refusedSources(fields: String) {
        #expect(throws: DecodingError.self) { try decode(overview(node(state: #""state":"read","sources":[\#(source(fields: fields))]"#))) }
    }

    @Test("a source twice in one node is refused")
    func sourceTwice() {
        #expect(throws: DecodingError.self) { try decode(overview(node(state: #""state":"read","sources":[\#(source()),\#(source())]"#))) }
    }

    @Test("a threshold is 1 to 100 percent and given once for a source", arguments: [
        #"[{"source":"max","sevenDayThreshold":0}]"#,
        #"[{"source":"max","sevenDayThreshold":101}]"#,
        #"[{"source":"max","sevenDayThreshold":80},{"source":"max","sevenDayThreshold":70}]"#,
    ])
    func refusedThresholds(json: String) {
        #expect(throws: DecodingError.self) { try decode(overview(node(), thresholds: json)) }
    }

    @Test("a hidden character in a name is shown as a question mark, and what the answer has besides is not read")
    func shown() throws {
        let answer = try decode(#"{"funding":{"nodes":[{"node":{"origin":"https://a.example","label":"a‮b"},"isHome":true,"state":"read","sources":[],"extra":1}]},"thresholds":[],"days":7}"#)
        #expect(answer.funding.nodes[0].label == "a?b")
    }

    @Test("the release a node names, and the reason a node could not be read, are shown with a hidden character as a question mark")
    func shownWords() throws {
        let answer = try decode(overview([
            node(),
            node("https://c.example", home: false, state: #""state":"notOffered","release":"0.7\u202E.0""#),
            node("https://d.example", home: false, state: #""state":"unreachable","reason":"no\u202E answer""#),
        ].joined(separator: ",")))
        #expect(answer.funding.nodes[1].state == .notOffered(release: "0.7?.0") && answer.funding.nodes[2].state == .unreachable(reason: "no? answer"))
    }
}
