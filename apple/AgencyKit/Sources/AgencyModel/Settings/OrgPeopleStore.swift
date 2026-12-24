import AgencyAPI
import Foundation
import Observation

/// Where the org's people are read from: the home node's Client API. `NodeClient` is the real one.
public protocol OrgPeopleSource: Sendable {
    func me() async throws -> Me
    func orgPeople(org: String) async throws -> OrgPeopleAnswer
    func orgChart(org: String) async throws -> OrgChartAnswer
}

extension NodeClient: OrgPeopleSource {}

/// What the node said of one org's people.
public struct OrgPeople: Equatable, Sendable, Identifiable {
    public let org: String
    public let orgLabel: String
    public let people: [OrgPerson]
    /// The accounts that only run teams, as the node lists them.
    public let hostingAccounts: [OrgHostingAccount]
    /// The agents of the org, from its chart. `nil` when the node draws no chart of the org (an org not written in units, a node that does not serve it): the count is not known, which is
    /// not none.
    public let agentCount: Int?
    /// Which of the people is the viewer, as the chart places the account; `nil` when the chart says none.
    public let viewerId: String?
    /// The seats no one has taken.
    public let seats: [OpenSeat]
    /// The changes that wait for the root key, as the node lists them.
    public let held: [RootChangeRef]
    /// Whether the node makes claim links for the open seats.
    public let canInvite: Bool

    public var id: String { org }

    public init(
        org: String, orgLabel: String, people: [OrgPerson], hostingAccounts: [OrgHostingAccount], agentCount: Int?, viewerId: String?,
        seats: [OpenSeat] = [], held: [RootChangeRef] = [], canInvite: Bool = false
    ) {
        self.org = org
        self.orgLabel = orgLabel
        self.people = people
        self.hostingAccounts = hostingAccounts
        self.agentCount = agentCount
        self.viewerId = viewerId
        self.seats = seats
        self.held = held
        self.canInvite = canInvite
    }
}

/// What an org's read came to: nothing yet, the node's answer, or a failure.
public typealias OrgPeopleReading = Reading<OrgPeople, String>

/// The people of the orgs whose root this node holds, for the settings' row 組織のメンバー.
///
/// The row is the owner's: an org the node does not give to the viewer (403) or does not serve (404) is left out, with no alert and no hint, and when no org is left the row is not
/// offered. Before the first read nothing is offered either, so that a viewer who is not the owner never sees the row come and go. A failed refresh leaves what was shown.
@MainActor
@Observable
public final class OrgPeopleStore {
    /// What each offered org's last read came to, in the order the orgs were given.
    public private(set) var readings: [OrgPeopleReading] = []
    /// The names of the offered orgs, in the order of `readings`: what this node holds, as the page says of it.
    public private(set) var heldOrgs: [String] = []
    /// How many times each org's people were read whole: what was sent before the last of them is in it.
    public private(set) var reads: [String: Int] = [:]
    @ObservationIgnored private var byOrg: [String: OrgPeopleReading] = [:]
    /// The refresh that was started last, which alone is shown: an earlier one that answers after it holds older answers.
    @ObservationIgnored private var newest = 0
    @ObservationIgnored private let source: any OrgPeopleSource

    public init(source: any OrgPeopleSource) {
        self.source = source
    }

    /// Whether any org is the viewer's to read: the row is drawn only then.
    public var isOffered: Bool { !readings.isEmpty }

    /// Asks the node who the viewer is, then reads the people of the orgs it holds the root of. An account that cannot be read leaves what is shown as it is.
    public func refresh() async {
        guard let me = try? await source.me() else { return }
        await refresh(orgs: me.orgs)
    }

    /// The orgs that are read, which are the ones this node holds the root of.
    func refresh(orgs candidates: [OrgRef]) async {
        newest += 1
        let mine = newest
        var offered: [OrgRef] = []
        var latest = byOrg
        var whole: [String] = []
        for candidate in candidates where candidate.isRoot {
            switch await read(candidate) {
            case .cancelled: return
            case .notTheViewers: latest[candidate.id] = nil
            case .reading(let reading):
                offered.append(candidate)
                if reading.whole != nil { whole.append(candidate.id) }
                // What is on screen for an org stays when a refresh fails.
                if latest[candidate.id]?.whole != nil, reading.whole == nil { continue }
                latest[candidate.id] = reading
            }
        }
        guard mine == newest else { return }
        for org in whole { reads[org, default: 0] += 1 }
        byOrg = latest
        readings = offered.compactMap { latest[$0.id] }
        heldOrgs = offered.map(\.label)
    }

    private enum Outcome {
        case cancelled
        case notTheViewers
        case reading(OrgPeopleReading)
    }

    private func read(_ candidate: OrgRef) async -> Outcome {
        do {
            let answer = try await source.orgPeople(org: candidate.id)
            let chart = await chartOf(candidate.id)
            let agents = chart.flatMap { $0.isInUnits ? $0.members.filter { $0.kind == .agent }.count : nil }
            return .reading(.complete(OrgPeople(
                org: candidate.id, orgLabel: candidate.label, people: answer.members, hostingAccounts: answer.nodes, agentCount: agents, viewerId: chart?.viewer,
                seats: answer.seats, held: answer.held, canInvite: answer.canInvite
            )))
        } catch NodeError.http(403, _) {
            return .notTheViewers
        } catch NodeError.http(404, _) {
            return .notTheViewers
        } catch NodeError.http(503, _) {
            return .reading(.unreadable(failures: [ReadFailure(why: Self.noReason)]))
        } catch NodeError.unreadable {
            return .reading(.unreadable(failures: [ReadFailure(why: Self.noReason)]))
        } catch where DeskStore.isCancelled(error) {
            return .cancelled
        } catch {
            return .reading(.unreadable(failures: [ReadFailure(why: DeskStore.reason(error))]))
        }
    }

    /// The org's chart, for the agents' count and for which person is the viewer. A chart that cannot be read leaves both unknown: the people are the answer, the chart only adds to it.
    private func chartOf(_ org: String) async -> OrgChartAnswer? {
        try? await source.orgChart(org: org)
    }

    /// The reason of an unreadable read whose reasons are not said: the node could not answer (503, or an answer that cannot be read), which is said plainly.
    public static let noReason = ""
}
