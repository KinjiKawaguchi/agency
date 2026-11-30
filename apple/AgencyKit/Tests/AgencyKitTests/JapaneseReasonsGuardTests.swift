import Foundation
import Testing

/// The reasons the app writes for a failure are words from the wording files (agency#1130). The Secure Enclave's are in the app target, which no test compiles, and
/// an English reason can be typed back into `DeskStore` anywhere, so the sources are read here, as `ChartFocusGuardTests` does.
@Suite("The app's failure reasons are in Japanese")
struct JapaneseReasonsGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "case NodeError.notSignedIn: Ja.Failure.notSignedIn", "a read without a sign-in says so in Japanese"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "case NodeError.sessionExpired: Ja.Desk.signInEnded", "an ended sign-in too"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "case NodeError.unreadable: Ja.Failure.unreadable", "an answer the app cannot read"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "case EnvelopeError.unknownKind: Ja.Paper.cannotAnswerHere", "a kind of request the app does not know"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "case let error as DeskReplyError: Ja.Failure.reply(error)", "a reply that cannot be made is not the name of a case"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "loading = .failed(Ja.Desk.signInEnded)", "the failed state of an ended sign-in"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "loading = .failed(Ja.Failure.notSignedIn)", "the failed state of a read with no sign-in"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "where message == NodeClient.noSuchConversationMessage: Ja.Failure.noSuchConversation", "the client's own sentence for a conversation it never asked about"),
        ("AgencyKit/Sources/AgencyModel/Key/KeyLoading.swift", "KeyProblem(reason: Ja.Failure.keyWentMissing, isTransient: true)", "a key that was stored and is gone, on the card of a key that cannot be used"),
        ("Shared/Native/KeychainStore.swift", "?? Ja.Failure.keychainError)", "a Keychain status the system has no message for"),
        ("Shared/Native/SecureEnclaveSigner.swift", "case .unavailable: Ja.Failure.noSecureEnclave", "a phone without a Secure Enclave says so in Japanese"),
        ("Shared/Native/SecureEnclaveSigner.swift", "case .accessControl(let reason): Ja.Failure.keyProtectionNotSet(reason)", "and one whose key protection cannot be set"),
        ("Shared/Native/SecureEnclaveSigner.swift", "?? Ja.Failure.unknownReason", "and one the system gave no reason for"),
    ]

    /// The English that was there, which must not come back.
    static let forbidden: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "\"Not signed in.\"", "English"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "\"The sign-in has ended.\"", "English"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "answer was not understood", "English"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "cannot be answered in this version", "English"),
        ("AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", "String(describing: error)", "a case name on a screen"),
        ("AgencyKit/Sources/AgencyModel/Key/KeyLoading.swift", "none was found.\"", "English"),
        ("Shared/Native/KeychainStore.swift", "\"Keychain error\"", "English"),
        ("Shared/Native/SecureEnclaveSigner.swift", "has no Secure Enclave.\"", "English"),
        ("Shared/Native/SecureEnclaveSigner.swift", "protection could not be set", "English"),
        ("Shared/Native/SecureEnclaveSigner.swift", "?? \"unknown\"", "English"),
    ]

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    static func found(in files: [String: String]) -> [String] {
        forbidden.filter { (files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("the reasons take their words from the wording files, and no English of before is left")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file) + Self.forbidden.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
        #expect(Self.found(in: files).isEmpty, Comment(rawValue: Self.found(in: files).joined(separator: "\n")))
    }

    @Test("the scan sees a missing line and an English line that came back, and not a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty && Self.found(in: complete).isEmpty)
        for line in Self.required {
            var without = complete
            without[line.file] = complete[line.file]?.replacingOccurrences(of: line.code, with: "")
            #expect(Self.missing(in: without).count >= 1, Comment(rawValue: "removing \(line.code) is seen"))
        }
        for line in Self.forbidden {
            #expect(Self.found(in: [line.file: TicketsScreenGuardTests.code("let x = \(line.code)")]).count == 1, Comment(rawValue: "\(line.code) is seen"))
            #expect(Self.found(in: [line.file: TicketsScreenGuardTests.code("// \(line.code)")]).isEmpty, Comment(rawValue: "a comment is not \(line.code)"))
        }
    }
}
