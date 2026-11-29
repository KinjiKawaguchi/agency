import Foundation
import Testing

/// The talk with agents is made of stores and rules that `AgencyModel` tests, and of lines in SwiftUI and app files that no test here compiles: that the
/// stores are made for the home node's client, that the kept messages are sent while the app is in front and when it leaves, that a conversation sends
/// what is kept and due, and that what is kept for a home node goes when it is forgotten. A line that is missing leaves a message "Sending…" for good or a
/// draft on a phone that forgot the node, and nothing else fails, so the source is read here, as `TicketsScreenGuardTests` does.
@Suite("The app wires the talk with agents")
struct TalkWiringGuardTests {
    private static func read(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    /// What each file has to say, each with why.
    static let required: [(file: String, code: String, why: String)] = [
        ("Shared/Native/NativeSession.swift", "talk = TalkStore(source: client)", "the list reads the home node's client"),
        ("Shared/Native/NativeSession.swift", "messageOutbox = MessageOutbox(storage: FileMessageOutboxStorage(host: homeNode.host), submitter: client)", "the kept messages are in a file of the home node and go to its client"),
        ("Shared/Native/NativeSession.swift", "messageSigner = signer.map { DeviceMessageSigner(poster: client, signer: $0) }", "a message is signed with the same device key as a decision, and without one nothing is signed"),
        ("Shared/Native/NativeSession.swift", "await messageOutbox.signInRan()", "what waited for the sign-in goes when it ran"),
        ("Shared/Native/NativeSession.swift", "await talk.refresh()", "the list is read again after the sign-in"),
        ("Shared/Shell/ShellModel.swift", "await messages.flush()", "the kept messages are sent while the app is in front"),
        ("Shared/Shell/ShellModel.swift", "OutboxBackground.finish(session.messageOutbox)", "what is due is sent in the time the system gives when the app leaves"),
        ("Shared/Shell/ShellScreen.swift", "talk: talkKit", "the organization screen is given the talk"),
        ("Shared/HomeNodeStore.swift", "FileMessageOutboxStorage.forget(host: host)", "a forgotten node leaves no message on the phone"),
        ("Shared/HomeNodeStore.swift", "TalkDraftDefaults.forget(host: host)", "a forgotten node leaves no draft on the phone"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "await outbox.flush() await store.refresh()", "a conversation sends what is kept and due before it reads, so that the thread says what the node holds after it"),
        ("AgencyKit/Sources/AgencyUI/Talk/ConversationScreen.swift", "try? await Task.sleep(for: .seconds(store.pollInterval))", "a conversation asks again soon while a reply is awaited and less often when quiet"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "await talk?.store.refresh()", "the store is read when the tab opens; without it `isAvailable` never turns true and nothing is offered"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "guard let talk, talk.store.isAvailable else { return nil }", "a card offers \"Talk to\" only once the node has let the owner read the agents"),
    ]

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("every line that connects the talk is in the app")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("the scan sees a file that misses a line, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        var without = complete
        without["Shared/Native/NativeSession.swift"] = complete["Shared/Native/NativeSession.swift"]?.replacingOccurrences(of: "await talk.refresh()", with: "")
        #expect(Self.missing(in: without).count == 1)
        var commented = complete
        commented["Shared/Shell/ShellScreen.swift"] = TicketsScreenGuardTests.code("// talk: talkKit")
        #expect(Self.missing(in: commented).count == 1)
    }
}
