#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The screen of the row 組織のメンバー: who is in each org the viewer holds the root of, the count of its agents, and the accounts that only run teams.
public struct MembersSettingsPage: View {
    private let store: OrgPeopleStore?
    private let onOpenOrganization: (() -> Void)?

    /// - Parameters:
    ///   - store: the people the node gave; none for a node that has no store (the row is then not offered).
    ///   - onOpenOrganization: opens the organization's tab, where the agents are seen.
    public init(store: OrgPeopleStore?, onOpenOrganization: (() -> Void)? = nil) {
        self.store = store
        self.onOpenOrganization = onOpenOrganization
    }

    public var body: some View {
        SettingsPage {
            SettingsHead(.members)
            if let store {
                OrgPeopleContent(
                    readings: store.readings, heldOrgs: store.heldOrgs, onOpenOrganization: onOpenOrganization, onTryAgain: { Task { await store.refresh() } }
                )
            }
        }
    }
}

/// The page's content, without the store: one part for each org, under its name when there is more than one, and once, after them, this node and the orgs it holds.
struct OrgPeopleContent: View {
    let readings: [OrgPeopleReading]
    let heldOrgs: [String]
    var onOpenOrganization: (() -> Void)?
    var onTryAgain: (() -> Void)?

    var body: some View {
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
            OrgPeopleBlocks(people: people, onOpenOrganization: onOpenOrganization)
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
