import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/members`, as far as the settings draw it: the org's people and the accounts that only run teams. The owner's alone (403 for anyone else, 404 from a node
/// that does not serve it). Devices, open seats, external parties and held changes are in the answer and are not read here.
public struct OrgPeopleAnswer: Decodable, Equatable, Sendable {
    public let org: String
    public let members: [OrgPerson]
    /// The accounts of the org that only run teams, in a definition written in units; the node leaves them out when there are none, and then the list is empty.
    public let nodes: [OrgHostingAccount]

    public init(org: String, members: [OrgPerson], nodes: [OrgHostingAccount] = []) {
        self.org = org
        self.members = members
        self.nodes = nodes
    }

    private enum Keys: String, CodingKey { case org, members, nodes }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        org = try container.decode(String.self, forKey: .org)
        members = try container.decode([OrgPerson].self, forKey: .members)
        nodes = try container.decodeIfPresent([OrgHostingAccount].self, forKey: .nodes) ?? []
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
