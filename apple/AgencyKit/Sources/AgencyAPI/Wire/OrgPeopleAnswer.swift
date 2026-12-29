import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/members`, as far as the settings draw it: the org's people, the accounts that only run teams, the seats no one has taken and the changes that wait for
/// the root key. The owner's alone (403 for anyone else, 404 from a node that does not serve it). Devices and external parties are in the answer and are not read here.
public struct OrgPeopleAnswer: Decodable, Equatable, Sendable {
    public let org: String
    public let members: [OrgPerson]
    /// The accounts of the org that only run teams, in a definition written in units; the node leaves them out when there are none, and then the list is empty.
    public let nodes: [OrgHostingAccount]
    /// The seats no one has taken.
    public let seats: [OpenSeat]
    /// The changes that wait for the root key, which the node gives on the root's node only and leaves out when none waits.
    public let held: [RootChangeRef]
    /// Whether the owner can make a claim link for an open seat here; the node leaves it out where it cannot.
    public let canInvite: Bool

    public init(org: String, members: [OrgPerson], nodes: [OrgHostingAccount] = [], seats: [OpenSeat] = [], held: [RootChangeRef] = [], canInvite: Bool = false) {
        self.org = org
        self.members = members
        self.nodes = nodes
        self.seats = seats
        self.held = held
        self.canInvite = canInvite
    }

    private enum Keys: String, CodingKey { case org, members, nodes, seats, held, canInvite }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        org = try container.decode(String.self, forKey: .org)
        members = try container.decode([OrgPerson].self, forKey: .members)
        nodes = try container.decodeIfPresent([OrgHostingAccount].self, forKey: .nodes) ?? []
        seats = try container.decode([OpenSeat].self, forKey: .seats)
        held = try container.decodeIfPresent([RootChangeRef].self, forKey: .held) ?? []
        canInvite = try container.decodeIfPresent(Bool.self, forKey: .canInvite) ?? false
    }
}

/// A seat no one has taken.
public struct OpenSeat: Decodable, Equatable, Sendable, Identifiable {
    public let id: String
    @Shown public private(set) var label: String

    public init(id: String, label: String) {
        self.id = id
        self.label = label
    }
}

/// A person of the org.
public struct OrgPerson: Decodable, Equatable, Sendable, Identifiable {
    public let id: String
    @Shown public private(set) var label: String
    public let role: OrgMember.Role

    public init(id: String, label: String, role: OrgMember.Role = .member) {
        self.id = id
        self.label = label
        self.role = role
    }
}

/// An account of the org that has no person and only runs teams.
public struct OrgHostingAccount: Decodable, Equatable, Sendable, Identifiable {
    public let id: String
    @Shown public private(set) var label: String

    public init(id: String, label: String) {
        self.id = id
        self.label = label
    }
}
