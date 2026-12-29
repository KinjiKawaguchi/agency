#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The screen of the row 組織のメンバー: who is in each org the viewer holds the root of, the count of its agents, the accounts that only run teams, the people who wait to take a seat
/// and the seats no one has taken.
public struct MembersSettingsPage: View {
    private let store: OrgPeopleStore?
    private let claims: SeatClaimsStore?
    private let onOpenOrganization: (() -> Void)?
    @State private var linked: LinkedSeat?
    @Environment(\.scenePhase) private var scenePhase

    /// - Parameters:
    ///   - store: the people the node gave; none for a node that has no store (the row is then not offered).
    ///   - claims: the claims that wait and the links to make; none for a page that only reads.
    ///   - onOpenOrganization: opens the organization's tab, where the agents are seen.
    public init(store: OrgPeopleStore?, claims: SeatClaimsStore? = nil, onOpenOrganization: (() -> Void)? = nil) {
        self.store = store
        self.claims = claims
        self.onOpenOrganization = onOpenOrganization
    }

    public var body: some View {
        SettingsPage {
            SettingsHead(.members)
            if let store {
                OrgPeopleContent(
                    readings: store.readings, heldOrgs: store.heldOrgs, onOpenOrganization: onOpenOrganization, onTryAgain: { Task { await store.refresh() } },
                    claims: claims, onLink: { org, seat in linked = LinkedSeat(org: org, seat: seat) }
                )
            }
        }
        // Read when the page is shown and again when the app returns to it: someone may have opened a link meanwhile.
        .task { await claims?.refresh() }
        .task(id: claims?.isAsking) { await claims?.followPrompt() }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Task { await store?.refresh(); await claims?.refresh() } }
        }
        .sheet(item: $linked) { linked in
            if let claims {
                ClaimLinkSheet(
                    seatLabel: linked.seat.label, make: { await claims.makeLink(org: linked.org, seat: linked.seat.id, email: $0) }, onClose: { self.linked = nil }
                )
            }
        }
    }
}

/// The seat whose claim link is being made.
private struct LinkedSeat: Identifiable {
    let org: String
    let seat: OpenSeat
    var id: String { "\(org).\(seat.id)" }
}

/// The page's content, without the store: one part for each org, under its name when there is more than one, and once, after them, this node and the orgs it holds.
struct OrgPeopleContent: View {
    let readings: [OrgPeopleReading]
    let heldOrgs: [String]
    var onOpenOrganization: (() -> Void)?
    var onTryAgain: (() -> Void)?
    var claims: SeatClaimsStore?
    var onLink: ((String, OpenSeat) -> Void)?

    var body: some View {
        if let claims, claims.reading == .failed, !readings.isEmpty {
            UnreadClaimsBlock(onRetry: { Task { await claims.retry() } })
        }
        ForEach(Array(readings.enumerated()), id: \.offset) { _, reading in
            VStack(alignment: .leading, spacing: 2 * Theme.spacing) {
                if readings.count > 1, let label = reading.whole?.orgLabel { Text(label).font(.headline).wrapping() }
                part(of: reading)
            }
        }
        // It is about the node and not about one org, so it stands outside the orgs' parts, further from the last one than two orgs stand from each other: with no heading it
        // would otherwise read as that org's.
        if !heldOrgs.isEmpty {
            SettingsBlock { NodeLine(name: Ja.Settings.Members.thisNode, note: Ja.Settings.Members.heldOrgs(heldOrgs)) }
                .padding(.top, 2 * Theme.spacing)
        }
    }

    @ViewBuilder
    private func part(of reading: OrgPeopleReading) -> some View {
        switch reading {
        case .loading, .partial:
            SkeletonCard().accessibilityLabel(Ja.Loading.loading)
        case .unreadable(let failures):
            if let failure = failures.first {
                if failure.why == OrgPeopleStore.noReason {
                    Text(Ja.Settings.Members.unreadable).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
                } else {
                    FailedRegion(what: Ja.Settings.title(of: .members), why: failure.why, onTryAgain: onTryAgain)
                }
            }
        case .complete(let people, _):
            if let claims { WaitingClaimsBlock(org: people.org, held: people.held, store: claims) }
            OrgPeopleBlocks(people: people, onOpenOrganization: onOpenOrganization)
            OpenSeatsBlock(
                seats: people.seats, isLinkable: { claims?.isLinkable(seat: $0.id, org: people.org, canInvite: people.canInvite) == true },
                onLink: { onLink?(people.org, $0) }
            )
        }
    }
}

private struct OrgPeopleBlocks: View {
    let people: OrgPeople
    var onOpenOrganization: (() -> Void)?

    var body: some View {
        SettingsBlock(heading: Ja.Settings.Members.peopleHeading) {
            if people.people.isEmpty {
                SettingsLine { Text(Ja.Settings.Members.noPeople).foregroundStyle(.secondary).wrapping() }
            } else {
                ForEach(people.people) { person in
                    SettingsLine {
                        HStack(spacing: 10) {
                            Text(name(of: person)).wrapping()
                            Spacer(minLength: 0)
                            if let note = note(of: person) { Text(note).font(.subheadline).foregroundStyle(.secondary) }
                        }
                    }
                }
            }
        }
        if let agents = people.agentCount {
            SettingsBlock(heading: Ja.Settings.Members.agentsHeading) {
                SettingsLine {
                    HStack(spacing: 10) {
                        Text(Ja.Settings.Members.agents(agents))
                        Spacer(minLength: 0)
                        if let onOpenOrganization {
                            Button(Ja.Settings.Members.agentsPointer, action: onOpenOrganization).buttonStyle(.plain).font(.subheadline).foregroundStyle(.secondary)
                        } else {
                            Text(Ja.Settings.Members.agentsPointer).font(.subheadline).foregroundStyle(.secondary)
                        }
                    }
                }
            }
        }
        if !people.hostingAccounts.isEmpty {
            SettingsBlock(heading: Ja.Settings.Members.nodesHeading) {
                ForEach(people.hostingAccounts) { account in
                    NodeLine(name: account.label, note: Ja.Settings.Members.runsTeamsOnly)
                }
            }
        }
    }

    /// The viewer's own line says that they hold the org's root key; the others say their role.
    private func note(of person: OrgPerson) -> String? {
        person.id == people.viewerId ? Ja.Settings.Members.rootKey : Ja.Settings.Members.role(person.role)
    }

    private func name(of person: OrgPerson) -> String {
        person.id == people.viewerId ? "\(person.label)（\(Ja.Settings.Members.you)）" : person.label
    }
}

/// One node's line: its name, and at the end what it does.
private struct NodeLine: View {
    let name: String
    let note: String

    var body: some View {
        SettingsLine {
            HStack(spacing: 10) {
                Text(name).wrapping()
                Spacer(minLength: 0)
                // Not `wrapping()`, which would give the note half the line: a short one stays at the end of the line and a long one wraps there.
                Text(note).font(.subheadline).foregroundStyle(.secondary).multilineTextAlignment(.trailing).fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}
#endif
