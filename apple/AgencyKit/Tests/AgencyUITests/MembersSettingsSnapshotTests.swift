#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The screen of 組織のメンバー at phone width: the people, the agents' count and the accounts that only run teams, a long unbroken name, an org with no chart, two orgs, and the
/// states before the answer and after a failure. Nothing is wider than the screen. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Members screen renderings", .serialized)
struct MembersSettingsSnapshotTests {
    private func people(_ org: String, label: String, names: [String], agents: Int?, hosting: [String] = [], viewer: String? = nil) -> OrgPeopleReading {
        .complete(OrgPeople(
            org: org, orgLabel: label, people: names.enumerated().map { OrgPerson(id: "p\($0.offset)", label: $0.element, role: $0.offset == 1 ? .answerer : .member) },
            hostingAccounts: hosting.map { OrgHostingAccount(id: $0, label: $0) }, agentCount: agents, viewerId: viewer
        ))
    }

    private func page(_ readings: [OrgPeopleReading]) -> some View {
        // The page's own scroll view draws nothing in a rendering: its content is drawn as it is laid out in it.
        VStack(alignment: .leading, spacing: 2 * Theme.spacing) {
            SettingsHead(.members)
            OrgPeopleContent(readings: readings, heldOrgs: readings.compactMap { $0.whole?.orgLabel }, onOpenOrganization: {}, onTryAgain: {})
        }
        .padding(Theme.gutter)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @Test("the people with the viewer marked, the count of agents and the accounts that only run teams, then a long name, an org with no count of agents, and two orgs")
    func drawn() {
        let states: [(String, [OrgPeopleReading])] = [
            ("members-sample", [people("acme", label: "Acme", names: ["Alice", "Bob"], agents: 9, hosting: ["build-1"], viewer: "p0")]),
            ("members-long-name", [people("acme", label: "Acme", names: [UIFixtures.unbrokenID, "Bob"], agents: 9, hosting: [UIFixtures.unbrokenID])]),
            ("members-no-agent-count", [people("acme", label: "Acme", names: ["Alice"], agents: nil)]),
            ("members-no-people", [people("acme", label: "Acme", names: [], agents: 0)]),
            ("members-two-orgs", [people("acme", label: "Acme", names: ["Alice"], agents: 9), people("lab", label: "Lab", names: ["Alice", "Carol"], agents: 2)]),
            ("members-long-org-name", [people("acme", label: UIFixtures.unbrokenID, names: ["Alice"], agents: 9, hosting: ["build-1"])]),
            (
                "members-three-orgs",
                [people("acme", label: "Acme", names: ["Alice"], agents: 9), people("lab", label: "Lab", names: ["Alice"], agents: 2), people("works", label: "Works", names: ["Alice"], agents: 1)]
            ),
            ("members-loading", [.loading]),
            ("members-unreadable", [.unreadable(failures: [ReadFailure(why: OrgPeopleStore.noReason)])]),
            ("members-failed", [.unreadable(failures: [ReadFailure(why: "HTTP 502")])]),
        ]
        for (name, readings) in states {
            for scheme in [ColorScheme.light, .dark] {
                let result = Snapshot.capture(name, page(readings), scheme: scheme)
                #expect(!result.png.isEmpty)
                #expect(result.size.width == Snapshot.phoneWidth, "\(name): \(result.size.width) points wide, the screen is \(Snapshot.phoneWidth)")
            }
        }
    }

    @Test("the list of the settings has the group 組織 and its row, with the counts at its end")
    func list() {
        let values = SettingsValues(deviceCount: 3, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "home.acme.example", people: .counts(people: 1, agents: 9))
        let result = Snapshot.capture("members-settings-list", SettingsList(groups: SettingsGroups.standard, values: values, selected: nil, open: { _ in }).padding(16))
        #expect(!result.png.isEmpty && result.size.width == Snapshot.phoneWidth)
    }
}
#endif
