import Foundation
import Testing
@testable import AgencyAPI

@Suite("The diagnostic report")
struct DiagnosticReportTests {
    private let app = AppBuild(version: "0.5.0", build: "412")

    private func report(_ payloads: [DiagnosticPayload]) -> DiagnosticReport {
        DiagnosticReport(client: .ios, app: app, os: "iOS 26.1", deviceClass: .iPhone, payloads: payloads)
    }

    private func payload(frames: Int = 1, reason: String? = nil) -> DiagnosticPayload {
        DiagnosticPayload(
            kind: .crash, from: "2026-12-04T08:00:00Z", to: "2026-12-04T08:00:05Z", signal: 11, terminationReason: reason,
            frames: (0..<frames).map { DiagnosticFrame(binary: "AgencyKit", uuid: "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5D", offset: $0, address: 4_295_000_000) }
        )
    }

    @Test("the shared sample is read, and written out again it is the same JSON")
    func sample() throws {
        let data = try Fixtures.sample("diagnostics")
        let read = try JSONDecoder().decode(DiagnosticReport.self, from: data)
        #expect(read.payloads.count == 4 && read.payloads.map(\.kind) == [.crash, .hang, .cpuException, .diskWrite])
        let written = try read.body
        let expected = try #require(JSONSerialization.jsonObject(with: data) as? NSDictionary)
        let actual = try #require(JSONSerialization.jsonObject(with: written) as? NSDictionary)
        #expect(actual == expected)
    }

    @Test("a report is canonical JSON, and a number or a text that is not there is left out")
    func body() throws {
        let text = String(decoding: try report([DiagnosticPayload(kind: .hang, from: "2026-12-04T09:10:00Z", to: "2026-12-04T09:10:03Z", hangMs: 3200, frames: [])]).body, as: UTF8.self)
        #expect(text == #"{"app":{"build":"412","version":"0.5.0"},"client":"ios","deviceClass":"iPhone","os":"iOS 26.1","payloads":[{"frames":[],"from":"2026-12-04T09:10:00Z","hangMs":3200,"kind":"hang","to":"2026-12-04T09:10:03Z"}]}"#)
    }

    @Test("a label is not empty, at most 64 characters, and holds no control or hidden character", arguments: [
        ("iOS 26.1", true), ("0.5.0", true), (String(repeating: "a", count: 64), true), (String(repeating: "a", count: 65), false), ("", false),
        ("iOS\n26", false), ("iOS\u{202E}26", false), ("iOS\u{200B}26", false), ("tab\tin", false),
    ])
    func labels(text: String, isValid: Bool) {
        #expect(DiagnosticReport.isLabel(text) == isValid, Comment(rawValue: text))
    }

    @Test("a report with a label the node refuses is not valid, whichever label it is")
    func identity() {
        func valid(os: String = "iOS 26.1", version: String = "0.5.0", build: String = "412") -> Bool {
            DiagnosticReport(client: .ios, app: AppBuild(version: version, build: build), os: os, deviceClass: .iPhone, payloads: []).hasValidLabels
        }
        #expect(valid() && !valid(os: "") && !valid(version: "") && !valid(build: "") && !valid(build: String(repeating: "9", count: 65)))
    }

    @Test("a report takes 20 payloads at most, from the first")
    func count() {
        let many = (0..<45).map { index in DiagnosticPayload(kind: .crash, from: "2026-12-04T08:00:00Z", to: "2026-12-04T08:00:05Z", signal: index, frames: []) }
        let taken = report([]).taking(many).payloads
        #expect(taken.count == 20 && taken.map(\.signal) == (0..<20).map { $0 })
        #expect(report([]).taking(Array(many.prefix(19))).payloads.count == 19)
        #expect(report([]).taking([]).payloads.isEmpty)
    }

    @Test("a report takes 64 KiB at most, and one more payload would not have fitted")
    func bytes() throws {
        let big = payload(frames: 128)
        let taken = report([]).taking(Array(repeating: big, count: 20))
        let size = try taken.body.count
        #expect(size <= DiagnosticReport.maxBytes && taken.payloads.count < 20, "20 of these are more than 64 KiB")
        let more = try report(Array(repeating: big, count: taken.payloads.count + 1)).body.count
        #expect(more > DiagnosticReport.maxBytes)
    }

    @Test("a payload that alone is over the limit is not taken, and nothing after it is taken past it")
    func tooBigAlone() {
        let huge = payload(reason: String(repeating: "x", count: 70_000))
        #expect(report([]).taking([huge, payload()]).payloads.isEmpty)
    }

    @Test("the end of a payload is read from its time, and a time that is not one has none")
    func end() {
        #expect(payload().end == Date(timeIntervalSince1970: 1_796_371_205))
        #expect(DiagnosticPayload(kind: .crash, from: "x", to: "yesterday", frames: []).end == nil)
    }

    @Test("the report is posted to /api/diagnostics with the write token, and the answer is read")
    func posted() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/diagnostics", json(#"{"accepted":1,"duplicates":0,"dropped":0}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        let answer = try await client.reportDiagnostics(report([payload()]))
        #expect(answer == DiagnosticAnswer(accepted: 1, duplicates: 0, dropped: 0))
        let post = try #require(transport.requests.last)
        #expect(post.method == "POST" && post.path == "/api/diagnostics" && post.headers["x-agency-token"] == "w-1")
        #expect(String(decoding: post.body ?? Data(), as: UTF8.self).hasPrefix(#"{"app":{"build":"412","version":"0.5.0"},"client":"ios""#))
    }

    @Test("a refusal is an error the caller can read the status of")
    func refused() async {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/diagnostics", json(#"{"error":"owner only"}"#, status: 403)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        await #expect(throws: NodeError.http(status: 403, message: "owner only")) { try await client.reportDiagnostics(report([payload()])) }
    }
}
