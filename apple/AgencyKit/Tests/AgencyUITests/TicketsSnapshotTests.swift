#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The screen of all the work drawn from made-up answers. The rule checked is that a page whose team keeps thousands of tickets in no epic does not draw
/// them all when it opens: the group is folded to its count (drawing thousands of rows at once took seconds and
/// hundreds of megabytes). With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Tickets renderings", .serialized)
struct TicketsSnapshotTests {
    private final class Source: TicketsSource, @unchecked Sendable {
        let answer: OrgTicketsAnswer
        init(open: Int, done: Int = 0) {
            let make = { (number: Int, status: String) in #"{"points":1,"pullRequests":[],"ref":"app#\#(number)","status":"\#(status)","team":"App","title":"Made-up ticket \#(number)"}"# }
            let tickets = ((0..<open).map { make($0 + 1, "next") } + (0..<done).map { make(open + $0 + 1, "done") }).joined(separator: ",")
            let json = #"{"org":"acme","generatedAt":"2026-11-24T12:00:00Z","teams":[{"org":"acme","team":"app","generatedAt":"2026-11-24T12:00:00Z","epics":[],"withoutEpic":[\#(tickets)]}],"unavailable":[]}"#
            answer = try! JSONDecoder().decode(OrgTicketsAnswer.self, from: Data(json.utf8))
        }

        func me() async throws -> Me {
            try JSONDecoder().decode(Me.self, from: Data(#"{"account":{"fingerprint":"x","id":"alice","label":"A"},"funding":[],"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[]}]}"#.utf8))
        }
        func about() async throws -> About { About(capabilities: ["tickets"]) }
        func orgTickets(org: String) async throws -> OrgTicketsAnswer { answer }
    }

    private func page(open: Int, done: Int = 0) async -> Snapshot.Result {
        let store = TicketsStore(source: Source(open: open, done: done), retry: .never)
        await store.refresh()
        return Snapshot.capture("tickets-\(open)-\(done)", TicketsPage(store: store, onSignInAgain: {}))
    }

    @Test("5,000 open tickets in no epic: the page draws the group folded to its count, and stays about as tall as a page of a few tickets")
    func thousandsAreNotDrawn() async {
        let folded = await page(open: 5_000)
        #expect(!folded.png.isEmpty && folded.size.width == Snapshot.phoneWidth)
        #expect(folded.size.height < 1_500, "the folded group is a line: \(folded.size.height) points")
    }

    @Test("2,400 done tickets with 25 open ones: the open are drawn, the done are one line, and the page is as tall as one of 25")
    func doneAreOneLine() async {
        let withDone = await page(open: 25, done: 2_400)
        let without = await page(open: 25)
        #expect(!withDone.png.isEmpty && withDone.size.width == Snapshot.phoneWidth)
        #expect(withDone.size.height > without.size.height && withDone.size.height < without.size.height + 150, "with \(withDone.size.height), without \(without.size.height)")
    }

    @Test("100 open tickets are drawn open, so that the page is far taller than one with 101 folded")
    func hundredIsOpen() async {
        let open = await page(open: 100)
        let folded = await page(open: 101)
        #expect(open.size.height > 3_000 && folded.size.height < 1_500, "open \(open.size.height), folded \(folded.size.height)")
    }
}
#endif
