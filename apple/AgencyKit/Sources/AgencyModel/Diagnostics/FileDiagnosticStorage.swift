import Foundation

/// What waits for the home node (`DiagnosticReporter`), in one file for one node: replaced whole and atomically. A file that cannot be read is no more than a report that is not
/// sent (what is in it is the system's account of a failure, nothing the owner wrote), so it is read as empty and the next write replaces it.
public struct FileDiagnosticStorage: DiagnosticStorage {
    private let url: URL

    public init(url: URL) {
        self.url = url
    }

    public func load() throws -> [DiagnosticEntry] {
        let data: Data
        do {
            data = try Data(contentsOf: url)
        } catch let error as CocoaError where error.code == .fileReadNoSuchFile || error.code == .fileNoSuchFile {
            return []
        }
        return try JSONDecoder().decode([DiagnosticEntry].self, from: data)
    }

    public func save(_ entries: [DiagnosticEntry]) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        let data = try encoder.encode(entries)
        #if os(iOS)
        // Readable after the first unlock, so that a report is kept with the phone locked.
        try data.write(to: url, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        #else
        try data.write(to: url, options: [.atomic])
        #endif
        #if canImport(Darwin)
        // What belongs to this device and this node is not restored on another.
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        var mutable = url
        try? mutable.setResourceValues(values)
        #endif
    }
}
