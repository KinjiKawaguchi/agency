import AgencyProtocol
import Foundation

extension NodeClient {
    /// The people who opened a claim link and wait for the owner: the owner's alone (403 for anyone else, 404 from a node that does not serve it).
    public func claims() async throws -> ClaimList {
        try await get("/api/claims")
    }

    /// Makes the claim link of an open seat for one address, on the node that holds the org's root key. A refusal of the address is thrown as `CodedRefusal`.
    public func makeClaimLink(org: String, seat: String, email: String) async throws -> ClaimLink {
        let body = Data(try CanonicalJSON.encode(.object([.init("email", .string(email))])).utf8)
        return try await write("POST", "/api/orgs/\(Self.segment(org))/seats/\(Self.segment(seat))/claim-link", body: body, codedStatuses: [400, 409])
    }

    /// Confirms a waiting claim, with the pairing code the owner was shown and compared with the person's screen.
    public func confirmClaim(_ id: String, pairingCode: String) async throws -> ClaimConfirmation {
        let body = Data(try CanonicalJSON.encode(.object([.init("pairingCode", .string(pairingCode))])).utf8)
        return try await write("POST", "/api/claims/\(Self.segment(id))/confirm", body: body)
    }

    /// Drops a waiting claim; the link stays spent.
    public func rejectClaim(_ id: String) async throws {
        _ = try await writeResponse("POST", "/api/claims/\(Self.segment(id))/reject", body: Data("{}".utf8))
    }
}
