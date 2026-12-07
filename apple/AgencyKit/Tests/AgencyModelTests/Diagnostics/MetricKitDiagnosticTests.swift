import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

@Suite("What a MetricKit diagnostic becomes")
struct MetricKitDiagnosticTests {
    private let begin = Date(timeIntervalSince1970: 1_796_400_000)
    private let end = Date(timeIntervalSince1970: 1_796_400_060)
    private let uuid = "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5D"

    private func diagnostic(hangSeconds: Double? = nil, tree: Data? = nil) -> MetricKitDiagnostic {
        MetricKitDiagnostic(
            kind: .crash, appVersion: "0.5.0", appBuild: "412", os: "iPhone OS 26.1 (23B85)", begin: begin, end: end, signal: 11, exceptionType: 1, exceptionCode: 2,
            terminationReason: "Namespace SIGNAL, Code 11", hangSeconds: hangSeconds, callStackTree: tree
        )
    }

    @Test("the identity, the span and the numbers are carried as they are")
    func carried() {
        let input = diagnostic().input
        #expect(input.kind == .crash && input.app == AppBuild(version: "0.5.0", build: "412") && input.os == "iPhone OS 26.1 (23B85)")
        #expect(input.from == begin && input.to == end)
        #expect(input.signal == 11 && input.exceptionType == 1 && input.exceptionCode == 2 && input.terminationReason == "Namespace SIGNAL, Code 11")
        #expect(input.hangMs == nil && input.frames.isEmpty)
    }

    @Test("a hang's length is in whole milliseconds", arguments: [(0.0, 0), (3.2, 3_200), (0.0004, 0), (0.0005, 1), (2.9996, 3_000), (86_400.0, 86_400_000)])
    func milliseconds(seconds: Double, expected: Int) {
        #expect(diagnostic(hangSeconds: seconds).input.hangMs == expected)
    }

    @Test("a hang's length that is not a length is left out", arguments: [-0.001, -5.0, Double.nan, Double.infinity, -Double.infinity, 1e300, 1e16])
    func notALength(seconds: Double) {
        #expect(diagnostic(hangSeconds: seconds).input.hangMs == nil)
    }

    @Test("the frames are read from the call stack tree")
    func frames() {
        let tree = Data(#"{"callStacks":[{"threadAttributed":true,"callStackRootFrames":[{"binaryUUID":"\#(uuid)","offsetIntoBinaryTextSegment":7,"binaryName":"AgencyKit","address":9}]}]}"#.utf8)
        #expect(diagnostic(tree: tree).input.frames == [DiagnosticInput.Frame(binary: "AgencyKit", uuid: uuid, offset: 7, address: 9)])
    }

    @Test("what is made of it passes the mapper as a report the node takes")
    func mapped() throws {
        let now = end.addingTimeInterval(60)
        let tree = Data(#"{"callStacks":[{"threadAttributed":true,"callStackRootFrames":[{"binaryUUID":"\#(uuid)","offsetIntoBinaryTextSegment":7,"binaryName":"AgencyKit","address":9}]}]}"#.utf8)
        let entry = try #require(DiagnosticMapper.entry(from: diagnostic(hangSeconds: 3.2, tree: tree).input, now: now))
        #expect(entry.payload.hangMs == 3_200 && entry.payload.frames.count == 1 && entry.os == "iPhone OS 26.1 (23B85)")
    }
}
