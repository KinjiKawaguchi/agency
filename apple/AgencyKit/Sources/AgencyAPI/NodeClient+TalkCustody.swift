import AgencyProtocol
import Foundation

extension NodeClient {
    /// Asks the org's root key to say which devices may write to a team's agents. Owner only, on the node that holds the root key: 403 for anyone else, 404 for an org or a team the
    /// definition does not name, 400 for a list the rule refuses, 409 with the reason for a state the change cannot take. A node without `talkCustodyChanges` answers 404.
    public func setTalkCustody(org: String, team: String, custody: [Custody]) async throws -> TalkCustodyAnswer {
        let body = Data(try CanonicalJSON.encode(.object([.init("custody", .array(custody.map { .string($0.rawValue) }))])).utf8)
        let answer: TalkCustodyAnswer = try await write("POST", "/api/orgs/\(Self.segment(org))/teams/\(Self.segment(team))/talk-custody", body: body)
        return try answer.checked(org: org, team: team)
    }
}
