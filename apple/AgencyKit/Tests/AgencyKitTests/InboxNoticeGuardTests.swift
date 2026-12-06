import Foundation
import Testing

/// The inbox says nothing of a copy that is fine (agency#2028): one quiet line over the list, from `InboxNotice`, as an inset of the scroll view; no sentence per team and no count
/// sentence. The sources are read, as `TicketsScreenGuardTests` does.
@Suite("The line over the inbox is wired as decided")
struct InboxNoticeGuardTests {
    private static func code(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    private static let desk = "AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift"

    @Test("the line comes from InboxNotice and is an inset of the scroll view, so that its coming keeps the list where it is read")
    func isAnInset() throws {
        let code = try Self.code(Self.desk)
        #expect(code.contains("InboxNotice(teams: store.teams)"), "what is said is decided in the model")
        #expect(code.components(separatedBy: ".safeAreaInset(edge: .top, spacing: 0) { noticeLine }").count == 3, "both layouts hold it as an inset")
        #expect(code.contains("if case .failed = store.readEnd"), "a failed read has its own block, and the line is not drawn with it")
    }

    @Test("the desk draws no sentence of its own for a team's copy, and the inbox no count sentence")
    func noSentences() throws {
        let desk = try Self.code(Self.desk)
        for word in ["isReplica", "neverRead", "staleCopy", "replicaNotice", "\"—\""] {
            #expect(!desk.contains(word), Comment(rawValue: "the desk draws \(word)"))
        }
        let pile = try Self.code("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift")
        #expect(!pile.contains("InboxSummary"), "the inbox has no count sentence")
    }
}
