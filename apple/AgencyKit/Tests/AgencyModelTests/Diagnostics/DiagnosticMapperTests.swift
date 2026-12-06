import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

@Suite("What MetricKit gave becomes what the node takes")
struct DiagnosticMapperTests {
    private let now = Date(timeIntervalSince1970: 1_796_400_000)
    private let app = AppBuild(version: "0.5.0", build: "412")
    private let uuid = "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5D"

    private func input(
        os: String = "iOS 26.1", app: AppBuild? = nil, from: TimeInterval = -60, to: TimeInterval = -50, reason: String? = nil, hangMs: Int? = nil,
        frames: [DiagnosticInput.Frame] = []
    ) -> DiagnosticInput {
        DiagnosticInput(
            kind: .crash, app: app ?? self.app, os: os, from: now.addingTimeInterval(from), to: now.addingTimeInterval(to), signal: 11, exceptionType: 1, exceptionCode: 2,
            terminationReason: reason, hangMs: hangMs, frames: frames
        )
    }

    private func frame(_ binary: String = "AgencyKit", uuid: String? = nil, offset: Int = 18_432, address: Int = 4_295_000_000) -> DiagnosticInput.Frame {
        DiagnosticInput.Frame(binary: binary, uuid: uuid ?? self.uuid, offset: offset, address: address)
    }

    private func payload(_ input: DiagnosticInput) -> DiagnosticPayload? { DiagnosticMapper.entry(from: input, now: now)?.payload }

    @Test("a payload is made as it was given, with its times as RFC 3339 and the identity of the app that had it")
    func whole() throws {
        let entry = try #require(DiagnosticMapper.entry(from: input(reason: "Namespace SIGNAL, Code 11", frames: [frame()]), now: now))
        #expect(entry.app == app && entry.os == "iOS 26.1")
        #expect(entry.payload == DiagnosticPayload(
            kind: .crash, from: "2026-12-04T15:59:00Z", to: "2026-12-04T15:59:10Z", signal: 11, exceptionType: 1, exceptionCode: 2,
            terminationReason: "Namespace SIGNAL, Code 11", frames: [DiagnosticFrame(binary: "AgencyKit", uuid: uuid, offset: 18_432, address: 4_295_000_000)]
        ))
    }

    @Test("a span that runs backwards is left out")
    func backwards() {
        #expect(payload(input(from: -50, to: -60)) == nil)
        #expect(payload(input(from: -50, to: -50)) != nil, "a span of no length is a span")
    }

    @Test("a span that ended more than 90 days ago, or more than a day ahead, is left out; at the edge it is kept")
    func window() {
        let day: TimeInterval = 86_400
        #expect(payload(input(from: -91 * day, to: -91 * day)) == nil)
        #expect(payload(input(from: -90 * day - 1, to: -90 * day - 1)) == nil)
        #expect(payload(input(from: -90 * day, to: -90 * day)) != nil)
        #expect(payload(input(from: -89 * day, to: -89 * day)) != nil)
        #expect(payload(input(from: 0, to: day)) != nil)
        #expect(payload(input(from: 0, to: day + 1)) == nil)
    }

    @Test("an identity the node would refuse in a report leaves the payload out")
    func identity() {
        #expect(payload(input(os: "")) == nil)
        #expect(payload(input(os: String(repeating: "a", count: 65))) == nil)
        #expect(payload(input(os: "iOS\n26")) == nil)
        #expect(payload(input(app: AppBuild(version: "", build: "1"))) == nil)
        #expect(payload(input(app: AppBuild(version: "1", build: "1\u{202E}"))) == nil)
        #expect(payload(input(os: String(repeating: "a", count: 64))) != nil)
    }

    @Test("no more than 128 frames, the innermost kept")
    func frames() throws {
        let many = (0..<200).map { frame(offset: $0) }
        let kept = try #require(payload(input(frames: many))).frames
        #expect(kept.count == 128 && kept.map(\.offset) == Array(0..<128))
        #expect(try #require(payload(input(frames: Array(many.prefix(128))))).frames.count == 128)
    }

    @Test("a binary that is not a file name leaves its frame out, and the other frames stay", arguments: [
        "", ".", "..", "a/b", "a\\b", "/usr/lib/x", "with\nnewline", "hid\u{202E}den", String(repeating: "a", count: 129),
    ])
    func binaries(name: String) throws {
        let kept = try #require(payload(input(frames: [frame("First"), frame(name), frame("Last")]))).frames
        #expect(kept.map(\.binary) == ["First", "Last"], Comment(rawValue: name))
    }

    @Test("a file name of 128 characters, or with a dot or a dash in it, is a file name")
    func goodBinaries() throws {
        let names = [String(repeating: "a", count: 128), "libswiftCore.dylib", "Agency-Kit_2", "a b"]
        #expect(try #require(payload(input(frames: names.map { frame($0) }))).frames.map(\.binary) == names)
    }

    @Test("a UUID that is not 8-4-4-4-12 hexadecimal digits leaves its frame out", arguments: [
        "", "5B1E6C4A2D3F4A7B9C8D0E1F2A3B4C5D", "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5", "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5DD",
        "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5G", "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C５D", "5B1E6C4A-2D3F-4A7B-9C8D0-E1F2A3B4C5D", "{5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5D}",
    ])
    func uuids(text: String) throws {
        let kept = try #require(payload(input(frames: [frame("First"), frame("Bad", uuid: text), frame("Last")]))).frames
        #expect(kept.map(\.binary) == ["First", "Last"], Comment(rawValue: text))
    }

    @Test("a UUID in lower case is one")
    func lowerCase() throws {
        #expect(try #require(payload(input(frames: [frame(uuid: uuid.lowercased())]))).frames.count == 1)
    }

    @Test("a number of a frame that is below zero leaves its frame out")
    func negatives() throws {
        let kept = try #require(payload(input(frames: [frame("First"), frame("A", offset: -1), frame("B", address: -1), frame("Zero", offset: 0, address: 0)]))).frames
        #expect(kept.map(\.binary) == ["First", "Zero"])
    }

    @Test("the termination reason is cut to 200 characters, and left out when it holds a control or hidden character")
    func reason() throws {
        #expect(try #require(payload(input(reason: String(repeating: "r", count: 200)))).terminationReason?.count == 200)
        #expect(try #require(payload(input(reason: String(repeating: "r", count: 300)))).terminationReason?.count == 200)
        #expect(try #require(payload(input(reason: "Namespace SIGNAL\n"))).terminationReason == nil)
        #expect(try #require(payload(input(reason: "a\u{202E}b"))).terminationReason == nil)
        #expect(try #require(payload(input(reason: nil))).terminationReason == nil)
    }

    @Test("a hang's length below zero is left out")
    func hang() throws {
        #expect(try #require(payload(input(hangMs: 3200))).hangMs == 3200)
        #expect(try #require(payload(input(hangMs: 0))).hangMs == 0)
        #expect(try #require(payload(input(hangMs: -1))).hangMs == nil)
    }
}
