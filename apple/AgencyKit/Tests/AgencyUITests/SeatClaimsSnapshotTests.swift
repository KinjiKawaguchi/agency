#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

private struct ListedClaims: SeatClaimsSource {
    let list: Result<[WaitingClaim], NodeError>
    func claims() async throws -> ClaimList { ClaimList(claims: try list.get()) }
    func makeClaimLink(org: String, seat: String, email: String) async throws -> ClaimLink { throw NodeError.http(status: 500, message: nil) }
    func confirmClaim(_ id: String, pairingCode: String) async throws -> ClaimConfirmation { throw NodeError.http(status: 409, message: nil) }
    func rejectClaim(_ id: String) async throws {}
}

private struct NoPeople: OrgPeopleSource {
    func me() async throws -> Me { throw NodeError.http(status: 500, message: nil) }
    func orgPeople(org: String) async throws -> OrgPeopleAnswer { throw NodeError.http(status: 500, message: nil) }
    func orgChart(org: String) async throws -> OrgChartAnswer { throw NodeError.http(status: 500, message: nil) }
}

/// The claims on the screen of 組織のメンバー and the sheet of a claim link, at phone width: nothing is wider than the screen. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to
/// look at.
@MainActor
@Suite("Seat claims renderings", .serialized)
struct SeatClaimsSnapshotTests {
    private func claim(prompt: ScreenPrompt? = nil, device: String = "Firefox") -> WaitingClaim {
        WaitingClaim(id: "acme.finance", org: "acme", seat: "finance", seatLabel: "経理", deviceLabel: device, pairingCode: "1234-5678", screenPrompt: prompt)
    }

    private var confirmation: RootChangeRef {
        RootChangeRef(id: "h-1", org: "acme", receivedAt: "2026-12-25T09:00:00Z", kind: "claimSeat", member: "finance", device: "d-12345678")
    }

    private func readings(held: [RootChangeRef] = [], canInvite: Bool = true) -> [OrgPeopleReading] {
        [.complete(OrgPeople(
            org: "acme", orgLabel: "Acme", people: [OrgPerson(id: "alice", label: "Alice", role: .member)], hostingAccounts: [], agentCount: 2, viewerId: "alice",
            seats: [OpenSeat(id: "finance", label: "経理"), OpenSeat(id: "sales", label: "営業")], held: held, canInvite: canInvite
        ))]
    }

    private func store(_ list: Result<[WaitingClaim], NodeError>) async -> SeatClaimsStore {
        let store = SeatClaimsStore(source: ListedClaims(list: list), people: OrgPeopleStore(source: NoPeople()))
        await store.refresh()
        return store
    }

    private func page(_ readings: [OrgPeopleReading], _ claims: SeatClaimsStore) -> some View {
        VStack(alignment: .leading, spacing: 2 * Theme.spacing) {
            SettingsHead(.members)
            OrgPeopleContent(readings: readings, heldOrgs: ["Acme"], claims: claims)
        }
        .padding(Theme.gutter)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func drawn(_ name: String, _ content: some View) {
        for scheme in [ColorScheme.light, .dark] {
            let result = Snapshot.capture(name, content, scheme: scheme)
            #expect(!result.png.isEmpty)
            #expect(result.size.width == Snapshot.phoneWidth, "\(name): \(result.size.width) points wide, the screen is \(Snapshot.phoneWidth)")
        }
    }

    @Test("a claim that waits, held for the key, asked on the node's screen, one the prompt can be raised for, a long browser name, and claims that could not be read")
    func claims() async {
        drawn("claims-waiting", page(readings(), await store(.success([claim()]))))
        drawn("claims-held", page(readings(held: [confirmation]), await store(.success([claim()]))))
        drawn("claims-asking", page(readings(held: [confirmation]), await store(.success([claim(prompt: .up)]))))
        drawn("claims-askable", page(readings(held: [confirmation]), await store(.success([claim(prompt: .ready)]))))
        drawn("claims-long-browser", page(readings(), await store(.success([claim(device: UIFixtures.unbrokenID)]))))
        drawn("claims-unread", page(readings(), await store(.failure(.http(status: 502, message: nil)))))
        drawn("claims-none-no-links", page(readings(canInvite: false), await store(.success([]))))
    }

    private func sheet(_ result: ClaimLinkResult?, email: String) -> some View {
        ClaimLinkForm(seatLabel: "経理", email: .constant(email), result: result, isSending: false, onMake: {}, onClose: {}).padding(Theme.gutter)
    }

    @Test("the sheet before a link is made, after a refused address, and with a link that opens on the node's machine only")
    func link() {
        drawn("claim-link-ask", sheet(nil, email: ""))
        drawn("claim-link-refused", sheet(.refused(Ja.Settings.Members.linkRefused(code: "claimEmailIsOwner")), email: "alice@example.com"))
        drawn("claim-link-made", sheet(.made(ClaimLink(link: "https://work.example.com/claim#0123456789abcdef0123456789abcdef", localOnly: true)), email: "carol@example.com"))
    }
}
#endif
