import AgencyProtocol
import Foundation

/// `GET /api/devices`: the account's devices in each of its orgs, and the devices waiting to be added.
public struct DeviceList: Decodable, Equatable, Sendable {
    public let orgs: [OrgDevices]
    public let requests: [DeviceRequest]
    /// What the node says about itself, only to its owner, so that a device waiting to be added can be told
    /// the exact command for this node's machine. Absent from every other answer.
    public let node: NodeHints?
}

/// A node's description of itself, for the pairing instructions.
public struct NodeHints: Decodable, Equatable, Sendable {
    public let url: String?
    public let dataDir: String?
    /// The command to approve a first device on the node's machine, written for a person to read and to
    /// copy: the path of the running program, `--dir` only when it differs from the default.
    public let command: String?
}

public struct OrgDevices: Decodable, Equatable, Sendable {
    public let org: String
    public let devices: [Device]
}

/// A device that is added to an org: its key may sign that person's decisions there.
public struct Device: Decodable, Equatable, Sendable {
    /// `d-` and the first 12 hex characters of the key's fingerprint.
    public let id: String
    @Shown public private(set) var label: String
    /// The key as the protocol writes it: bare base64 for Ed25519, `p256:` and base64 for P-256.
    public let publicKey: String
    public let addedAt: Instant
    /// Where the device's key is kept, as the device that added it said (capability `deviceCustody`); `nil` for a device added before it
    /// existed, which the node counts as a file.
    public let custody: Custody?
}

/// A device that asked to be added and waits for one of the person's devices (or the node's terminal) to add it.
public struct DeviceRequest: Decodable, Equatable, Sendable {
    public let deviceId: String
    @ShownWithRaw public private(set) var label: String
    /// `dbc2-9825-1c51`: what the person compares on both devices.
    public let pairingCode: String
    public let publicKey: String
    public let requestedAt: Instant
    /// Where the key of the device that asked is kept, as it said; `nil` when it said none. The approving device signs it into the change.
    public let custody: Custody?
    /// How the request reached the node, as the node saw it when it took the request (never from anything the request says); `nil` for a request
    /// kept before the node wrote it, which is said as not recorded and never guessed.
    public let via: RequestVia?

    /// The label as the node wrote it, for what is signed and sent back (the change that adds the device): never the shown one.
    public var rawLabel: String { $label }
}

/// How a device request reached the node: through Access signed in as an address, through the configured OIDC provider as a subject, or as a
/// direct local request on the node's machine (no sign-in), which is the one an agent on that machine can make. A claim the screen shows beside
/// the pairing code, not something Agency checked on the device that asked. A form this app does not read is `unknown`, with no address.
public struct RequestVia: Decodable, Equatable, Sendable {
    public enum Kind: String, OpenWireEnum {
        case access, oidc, local, unknown
    }

    public let kind: Kind
    /// The Access sign-in's address, for `access` only.
    @ShownIfPresent public private(set) var email: String?
    /// The provider's subject, for `oidc` only.
    @ShownIfPresent public private(set) var subject: String?

    private enum Keys: String, CodingKey { case kind, email, subject }

    public init(from decoder: any Decoder) throws {
        guard let container = try? decoder.container(keyedBy: Keys.self) else {
            kind = .unknown
            email = nil
            subject = nil
            return
        }
        kind = (try? container.decode(Kind.self, forKey: .kind)) ?? .unknown
        // Only the field a kind says it has is read: an address on a kind that has none is not shown.
        email = kind == .access ? (try? container.decodeIfPresent(String.self, forKey: .email)) ?? nil : nil
        subject = kind == .oidc ? (try? container.decodeIfPresent(String.self, forKey: .subject)) ?? nil : nil
    }
}
