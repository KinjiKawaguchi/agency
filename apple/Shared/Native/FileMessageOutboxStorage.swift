import AgencyModel
import Foundation
import os

/// The messages to agents kept on this device until the node has taken them (`MessageOutbox`), one file for each home node, in Application Support.
///
/// The file is kept as the decisions' is (`FileOutboxStorage`): replaced whole and atomically, readable after the first unlock so that a send can read it
/// with the phone locked, and left out of backups, since it holds what the owner wrote and nothing but this device sends it.
struct FileMessageOutboxStorage: MessageOutboxStorage {
    private static let logger = Logger(subsystem: "agency.app", category: "message-outbox")
    private let url: URL

    init(host: String) {
        url = Self.url(host: host)
    }

    private static func url(host: String) -> URL {
        let directory = (try? FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true))
            ?? FileManager.default.temporaryDirectory
        let safe = host.map { $0.isLetter || $0.isNumber || $0 == "." || $0 == "-" ? String($0) : "_" }.joined()
        return directory.appendingPathComponent("agency", isDirectory: true).appendingPathComponent("messages-\(safe).json")
    }

    /// Removes what is kept for the home node at `host` (it is forgotten).
    static func forget(host: String) {
        try? FileManager.default.removeItem(at: url(host: host))
        try? FileManager.default.removeItem(at: url(host: host).appendingPathExtension("corrupt"))
    }

    /// What is kept, read without changing anything: a file that cannot be decoded throws, where `load()` keeps it aside and says there is nothing. For counting what
    /// forgetting would discard, where "nothing" must not be said of a file that holds something.
    func readWithoutMoving() throws -> [PendingMessage] {
        let data: Data
        do {
            data = try Data(contentsOf: url)
        } catch let error as CocoaError where error.code == .fileReadNoSuchFile || error.code == .fileNoSuchFile {
            return []
        }
        return try Self.decoder.decode([PendingMessage].self, from: data)
    }

    /// Only "there is no file" is nothing kept. A file that exists and cannot be read now throws: the outbox then keeps nothing new, because writing
    /// would replace what is in the file.
    func load() throws -> [PendingMessage] {
        let data: Data
        do {
            data = try Data(contentsOf: url)
        } catch let error as CocoaError where error.code == .fileReadNoSuchFile || error.code == .fileNoSuchFile {
            return []
        }
        do {
            return try Self.decoder.decode([PendingMessage].self, from: data)
        } catch {
            // A file that cannot be read is kept aside, not overwritten: what is in it is what the owner wrote.
            Self.logger.error("The messages file could not be read; it is kept as messages.corrupt")
            try? FileManager.default.removeItem(at: url.appendingPathExtension("corrupt"))
            try? FileManager.default.moveItem(at: url, to: url.appendingPathExtension("corrupt"))
            return []
        }
    }

    func save(_ entries: [PendingMessage]) throws {
        try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        let data = try Self.encoder.encode(entries)
        #if os(iOS)
        try data.write(to: url, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        #else
        try data.write(to: url, options: [.atomic])
        #endif
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        var mutable = url
        try? mutable.setResourceValues(values)
    }

    /// The same coding as the model's file storage (`FileMessageStorage`), so that a file one wrote the other reads.
    private static var decoder: JSONDecoder {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return decoder
    }

    private static var encoder: JSONEncoder {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .iso8601
        encoder.outputFormatting = [.sortedKeys]
        return encoder
    }
}
