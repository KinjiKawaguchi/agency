import AgencyProtocol
import Foundation

// The owner's side of a seat's claim (`docs/protocol.md`, "Claim link"): the link made, and the people who wait confirmed or refused.

/// The node's own prompt for a claim's held confirmation. Absent when a confirm from this asker would raise none.
public enum ScreenPrompt: String, OpenWireEnum, Equatable {
    /// The prompt is on the node's screen now.
    case up
    /// A confirm would raise it.
    case ready
    case unknown
}

/// A person who opened a seat's claim link and waits for the owner: what the owner compares with that person's screen.
public struct WaitingClaim: Decodable, Equatable, Sendable, Identifiable {
    /// The org's id, a dot and the seat's id: what a confirm or a refusal is sent to.
    public let id: String
    public let org: String
    public let seat: String
    @Shown public private(set) var seatLabel: String
    /// What the person's browser calls itself.
    @Shown public private(set) var deviceLabel: String
    /// Compared by eye with the person's screen, and sent back with the confirm.
    public let pairingCode: String
    public let screenPrompt: ScreenPrompt?

    public init(id: String, org: String, seat: String, seatLabel: String, deviceLabel: String, pairingCode: String, screenPrompt: ScreenPrompt? = nil) {
        self.id = id
        self.org = org
        self.seat = seat
        self.seatLabel = seatLabel
        self.deviceLabel = deviceLabel
        self.pairingCode = pairingCode
        self.screenPrompt = screenPrompt
    }
}

/// `GET /api/claims`: the claims that wait, oldest first. The owner's alone. An answer with a claim whose id is not its org and seat, or with no pairing code, is refused whole.
public struct ClaimList: Decodable, Equatable, Sendable {
    public let claims: [WaitingClaim]

    public init(claims: [WaitingClaim]) { self.claims = claims }

    private enum Keys: String, CodingKey { case claims }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        claims = try container.decode([WaitingClaim].self, forKey: .claims)
        guard claims.allSatisfy({ $0.id == "\($0.org).\($0.seat)" && !$0.pairingCode.isEmpty }) else {
            throw DecodingError.dataCorruptedError(forKey: .claims, in: container, debugDescription: "a claim's id or pairing code is not as documented")
        }
    }
}

/// A claim link just made. It holds the secret code, which the node answers this once, so it is in no description of the value.
public struct ClaimLink: Decodable, Equatable, Sendable, CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {
    public let link: String
    /// The link opens on the node's own machine only.
    public let localOnly: Bool

    static let mostLink = 2048

    public init(link: String, localOnly: Bool) {
        self.link = link
        self.localOnly = localOnly
    }

    private enum Keys: String, CodingKey { case link, localOnly }

    /// A link is copied as it is, so one that is not an address, has a hidden character or is past its bound is refused whole, never cut or cleaned.
    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        link = try container.decode(String.self, forKey: .link)
        localOnly = try container.decode(Bool.self, forKey: .localOnly)
        guard link.hasPrefix("http"), link.utf16.count <= Self.mostLink, !NodeLabel.hasHidden(link) else {
            throw DecodingError.dataCorruptedError(forKey: .link, in: container, debugDescription: "the link is not an address")
        }
    }

    public var description: String { "ClaimLink(localOnly: \(localOnly))" }
    public var debugDescription: String { description }
    public var customMirror: Mirror { Mirror(self, children: ["localOnly": localOnly]) }
}

/// What a confirm came to: signed, with the version that has the member, or held for the org key's signature (202, with the handle of the held change).
public enum ClaimConfirmation: Decodable, Equatable, Sendable {
    case signed
    case held

    private enum Keys: String, CodingKey { case version, pending }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        if try container.decodeIfPresent(Int.self, forKey: .version) != nil {
            self = .signed
        } else if try container.decodeIfPresent(String.self, forKey: .pending) != nil {
            self = .held
        } else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "neither a version nor a held change"))
        }
    }
}
