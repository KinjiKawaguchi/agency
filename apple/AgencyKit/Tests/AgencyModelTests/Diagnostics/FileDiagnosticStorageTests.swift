import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

@Suite("The file the reports wait in")
struct FileDiagnosticStorageTests {
    private func directory() throws -> URL {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("diagnostics-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        return url
    }

    private func entry(_ signal: Int) -> DiagnosticEntry {
        DiagnosticEntry(
            app: AppBuild(version: "0.5.0", build: "412"), os: "iOS 26.1",
            payload: DiagnosticPayload(
                kind: .crash, from: "2026-12-04T08:00:00Z", to: "2026-12-04T08:00:05Z", signal: signal, terminationReason: "x",
                frames: [DiagnosticFrame(binary: "AgencyKit", uuid: "5B1E6C4A-2D3F-4A7B-9C8D-0E1F2A3B4C5D", offset: 1, address: 2)]
            )
        )
    }

    @Test("what is saved is read back whole, in order, and a save replaces what was there")
    func roundTrip() throws {
        let storage = FileDiagnosticStorage(url: try directory().appendingPathComponent("diagnostics.json"))
        try storage.save([entry(1), entry(2)])
        #expect(try storage.load() == [entry(1), entry(2)])
        try storage.save([entry(3)])
        #expect(try storage.load() == [entry(3)])
        try storage.save([])
        #expect(try storage.load().isEmpty)
    }

    @Test("there is nothing kept when there is no file, and the folder is made when the first is saved")
    func missing() throws {
        let url = try directory().appendingPathComponent("agency", isDirectory: true).appendingPathComponent("diagnostics.json")
        let storage = FileDiagnosticStorage(url: url)
        #expect(try storage.load().isEmpty)
        try storage.save([entry(1)])
        #expect(FileManager.default.fileExists(atPath: url.path))
    }

    @Test("a file that cannot be read throws, and the reporter then starts with nothing, which the next write replaces")
    func corrupt() async throws {
        let url = try directory().appendingPathComponent("diagnostics.json")
        try Data("not json".utf8).write(to: url)
        let storage = FileDiagnosticStorage(url: url)
        #expect(throws: (any Error).self) { try storage.load() }
        try storage.save([entry(1)])
        #expect(try storage.load() == [entry(1)])
    }

    @Test("a reporter that starts from the file sends what waited in it")
    @MainActor
    func reporterStartsFromTheFile() async throws {
        let url = try directory().appendingPathComponent("diagnostics.json")
        try FileDiagnosticStorage(url: url).save([entry(1), entry(2)])
        let sender = RecordingSender()
        let reporter = DiagnosticReporter(sender: sender, storage: FileDiagnosticStorage(url: url), client: .ios, deviceClass: .iPhone, standing: { .member }, now: { Date(timeIntervalSince1970: 1_796_400_000) })
        #expect(reporter.entries.count == 2)
        await reporter.send()
        #expect(await sender.count == 1 && reporter.entries.isEmpty)
        #expect(try FileDiagnosticStorage(url: url).load().isEmpty)
    }
}

private actor RecordingSender: DiagnosticSending {
    private var reports: [DiagnosticReport] = []
    var count: Int { reports.count }

    func reportDiagnostics(_ report: DiagnosticReport) async throws -> DiagnosticAnswer {
        reports.append(report)
        return DiagnosticAnswer(accepted: report.payloads.count, duplicates: 0, dropped: 0)
    }
}
