import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The one line over the inbox")
struct InboxNoticeTests {
    private let now = Date(timeIntervalSince1970: 1_795_000_000)

    private func replica(fetchedAt: String? = "2026-11-24T10:00:00Z", error: String? = nil, errorCode: String? = nil) -> Team {
        var source: [String: Any] = ["kind": "replica", "triedAt": "2026-11-24T12:00:00Z"]
        if let fetchedAt { source["fetchedAt"] = fetchedAt }
        if let error { source["error"] = error }
        if let errorCode { source["errorCode"] = errorCode }
        return Teams.team(source: source)
    }

    @Test("nothing is said for a team on this node, for a copy that was read and whose refresh did not fail, and for no team")
    func nothing() {
        #expect(InboxNotice(teams: []) == nil)
        #expect(InboxNotice(teams: [Teams.team()]) == nil)
        #expect(InboxNotice(teams: [replica(), replica(fetchedAt: "2026-11-20T10:00:00Z")]) == nil)
    }

    @Test("a copy whose refresh failed says when it was read, in the web's words")
    func copyThatFailed() throws {
        let notice = try #require(InboxNotice(teams: [replica(error: "refused")]))
        #expect(notice.words(now: now).hasSuffix("に読んだ写し"))
        #expect(!notice.words(now: now).contains("refused"), "the reason is not said over the inbox")
    }

    @Test("a copy whose refresh failed with a code and no text is a failed refresh all the same, and the code is not said over the inbox")
    func copyThatFailedWithACode() throws {
        let notice = try #require(InboxNotice(teams: [replica(errorCode: "refused")]))
        #expect(notice.words(now: now).hasSuffix("に読んだ写し"))
        #expect(replica(errorCode: "refused").isUnreachable && replica(errorCode: "somethingNew").isUnreachable)
        #expect(!replica().isUnreachable)
    }

    @Test("a copy that was never read says so, and a node that is out of reach is not named")
    func neverRead() throws {
        let notice = try #require(InboxNotice(teams: [replica(fetchedAt: nil)]))
        #expect(notice == .unread)
        #expect(notice.words(now: now) == "まだ読めていません")
    }

    @Test("the oldest copy whose refresh failed is the one said, and a copy that failed comes before one never read")
    func order() throws {
        let newer = replica(fetchedAt: "2026-11-24T11:00:00Z", error: "refused")
        let older = replica(fetchedAt: "2026-11-23T11:00:00Z", error: "refused")
        let fine = replica(fetchedAt: "2026-11-01T11:00:00Z")
        let never = replica(fetchedAt: nil)
        let oldest = try #require(ISO8601DateFormatter().date(from: "2026-11-23T11:00:00Z"))
        #expect(InboxNotice(teams: [newer, older, fine]) == .copy(since: oldest))
        #expect(InboxNotice(teams: [never, newer, older]) == .copy(since: oldest))
        #expect(InboxNotice(teams: [never, fine]) == .unread)
    }

    @Test("a copy with no error is never said to be out of reach, whatever its age")
    func noErrorNoNotice() {
        let ancient = replica(fetchedAt: "2020-01-01T00:00:00Z")
        #expect(InboxNotice(teams: [ancient]) == nil)
    }
}
