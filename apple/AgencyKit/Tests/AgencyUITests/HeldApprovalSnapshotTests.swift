#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The approval of a held change at phone width: the card that offers it, and the sheet with every field of a change whose key and name are long.
@MainActor
@Suite("Held approval renderings", .serialized)
struct HeldApprovalSnapshotTests {
    private struct Approver: HeldApprover {
        let ownCustody: Custody? = .hardware
        func terms(org: String, id: String) async throws -> HeldApprovalTerms {
            let text = #"{"org":"acme","root":"r","account":"alice","after":2,"afterDigest":"d","custody":"hardware","change":{"id":"h","org":"acme","kind":"addDevice","member":"bob","label":"iPhone 17 Pro, the one in the drawer","device":"\#(UIFixtures.unbrokenID)","key":"p256:BCCcMXtjeTXdPaHFT2NJXfsx+X0pPfCFcQMgWVyarLg/3eTGn8F6DHTCDMaSZi8EmJK6N6S6R9LHDNipmYY5H5s=","keyCustody":"hardware","what":"w","receivedAt":"2026-12-17T12:00:00Z"}}"#
            return try JSONDecoder().decode(HeldApprovalTerms.self, from: Data(text.utf8))
        }
        func approve(_ terms: HeldApprovalTerms) async throws -> HeldApproved { HeldApproved(org: "acme", version: 3) }
    }

    private func item() throws -> RootChangeNotice.Item {
        let text = #"{"account":{"id":"alice","label":"A","fingerprint":"f"},"funding":[],"orgs":[{"id":"acme","label":"アクミ","isRoot":true,"teams":[]}],"rootApprovals":[],"rootChanges":[{"id":"h","org":"acme","receivedAt":"2026-12-17T11:00:00Z","kind":"addDevice","member":"bob","label":"iPhone 17 Pro, the one in the drawer"}]}"#
        return try #require(RootChangeNotice(me: JSONDecoder().decode(Me.self, from: Data(text.utf8)))?.items.first)
    }

    private func check(_ name: String, _ view: some View) {
        for scheme in [ColorScheme.light, .dark] {
            let result = Snapshot.capture(name, view, scheme: scheme)
            #expect(!result.png.isEmpty)
            #expect(result.size.width == Snapshot.phoneWidth, "\(result.size.width) points wide, the screen is \(Snapshot.phoneWidth)")
        }
    }

    @Test("the card that offers it, the sheet that asks, and what it says once signed")
    func drawn() async throws {
        let item = try item()
        check("held-approval-card", SignatureCard(item: item, now: Date(timeIntervalSince1970: 1_797_508_800), onApprove: {}))
        let store = HeldApprovalStore(approver: Approver())
        await store.open(item)
        check("held-approval-sheet", HeldApprovalContent(opened: try #require(store.opened), onConfirm: {}, onRetry: {}, onClose: {}))
        await store.confirm()
        check("held-approval-signed", HeldApprovalContent(opened: try #require(store.opened), onConfirm: {}, onRetry: {}, onClose: {}))
    }

    @Test("on the Mac, the approval's sheet is a sheet wide and tall enough to read, however long a field is")
    func macSheet() async throws {
        let store = HeldApprovalStore(approver: Approver())
        await store.open(try item())
        let content = HeldApprovalContent(opened: try #require(store.opened), onConfirm: {}, onRetry: {}, onClose: {})
        let size = NSHostingView(rootView: HeldApprovalSheet(content: content)).fittingSize
        #expect(size.width == 420, "\(size.width) by \(size.height) points")
        #expect(size.height >= 420, "\(size.width) by \(size.height) points")
    }
}
#endif
