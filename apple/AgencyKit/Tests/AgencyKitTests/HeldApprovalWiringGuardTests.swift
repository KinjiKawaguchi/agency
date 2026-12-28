import Foundation
import Testing

/// The approval of a held change reaches the owner through lines of the app and of SwiftUI files, which no test on Linux compiles. The source is read here, as
/// `ConvergenceWiringGuardTests` does.
@Suite("The inbox approves a held change")
struct HeldApprovalWiringGuardTests {
    private static func code(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    @Test("the app signs with this device's key, reads the desk afresh after an approval, and gives the store to the desk")
    func made() throws {
        let session = try Self.code("Shared/Native/NativeSession.swift")
        #expect(session.contains("HeldApprovalStore(approver: HeldApprovalSender(poster: client, signer: signer)) { await cache.invalidate() await inbox.refresh() }"))
        #expect(try Self.code("Shared/Shell/ShellScreen.swift").contains("approvals: session.heldApprovals"))
    }

    @Test("a card offers it only on a device that is added and that the change is offered to, and the desk holds the sheet, which outlives the card")
    func offered() throws {
        let desk = try Self.code("AgencyKit/Sources/AgencyUI/Desk/DeskScreen.swift")
        #expect(desk.contains("guard let approvals, pairing?.isReady == true, approvals.offers(item) else { return nil }"))
        #expect(desk.contains(".heldApprovalSheet(approvals)") && desk.contains("approval: approval(of:)"))
        #expect(try Self.code("AgencyKit/Sources/AgencyUI/Inbox/InboxPile.swift").contains("onApprove: approval($0)"))
    }

    @Test("a signature card opens the whole change, with the command to copy")
    func opened() throws {
        let card = try Self.code("AgencyKit/Sources/AgencyUI/Inbox/InboxCard.swift")
        #expect(card.contains("Button { isOpen = true } label: { facts"))
        #expect(card.contains(".sheet(isPresented: $isOpen) { RootChangeSheet(item: item, now: now) { isOpen = false } }"))
        let sheet = try Self.code("AgencyKit/Sources/AgencyUI/Inbox/RootChangeSheet.swift")
        #expect(sheet.contains("Text(item.what).font(.headline)") && !sheet.contains("lineLimit"))
        #expect(sheet.contains("Pasteboard.copy(RootChangeNotice.command)"))
    }

    @Test("the sheet draws every line of the terms, and only its Approve confirms")
    func drawn() throws {
        let sheet = try Self.code("AgencyKit/Sources/AgencyUI/Inbox/HeldApprovalSheet.swift")
        #expect(sheet.contains("ForEach(HeldApprovalLine.all(of: terms, org: opened.item.org))"))
        #expect(sheet.contains("Button(action: onConfirm) { Text(Ja.HeldApproval.confirm)"))
        #expect(sheet.components(separatedBy: "action: onConfirm").count == 2)
    }
}
