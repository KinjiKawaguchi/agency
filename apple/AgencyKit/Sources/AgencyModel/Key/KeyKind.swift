import Foundation

/// What the device has to confirm with, as the system names it: the words of a confirmation name it, so that a Touch ID phone never says Face ID.
public enum Biometry: Equatable, Sendable {
    case faceID
    case touchID
    /// No biometry (an iPad without Touch ID, or none that the system reports): the passcode alone confirms.
    case none
}

/// What a key asks of the person for each use, named apart from the system's flags so that which key asks what is decided, and tested, here.
public enum KeyConfirmation: Equatable, Sendable {
    /// The current set of faces or fingers, and nothing else: adding or removing one destroys the key.
    case currentBiometrySet
    /// The person is there: the biometry, or else the device's passcode or the Mac's password.
    case presence
}

/// How a key is made and kept. It decides what the key asks, when it can be used, and under which Keychain account its handle is.
public enum KeyKind: Equatable, Sendable {
    /// An iPhone's or iPad's key made to be used with the passcode: it is destroyed when the passcode is removed.
    case passcode
    /// An iPhone's or iPad's earlier key, made to take Face ID or Touch ID alone: it stays in use until the person moves it.
    case biometryAlone
    /// A Mac's key: Touch ID or the Mac's password.
    case mac

    public var confirmation: KeyConfirmation { self == .biometryAlone ? .currentBiometrySet : .presence }

    /// Whether the key and its handle go when the passcode does: only a key that takes the passcode (without one, `presence` would confirm nothing).
    public var isDestroyedWithPasscode: Bool { self == .passcode }

    /// The Keychain account of the key's handle: the passcode kind has its own, so that neither kind replaces the other.
    public func account(host: String) -> String { self == .passcode ? "passcode-key.\(host)" : "device-key.\(host)" }

    /// The kinds a device looks for, in order: a key made to take the passcode before one that takes the biometry alone.
    public static func lookOrder(isMac: Bool) -> [KeyKind] { isMac ? [.mac] : [.passcode, .biometryAlone] }
}

/// How this device's key asks the person to confirm each signature: the iPhone and iPad with their biometry or the device passcode, the Mac with
/// Touch ID or the account's password. None has a rule that needs a biometric, because a device may have none, or be used closed, and a biometric
/// that is locked out has to have another way. `faceID` and `touchID` are keys that were made to take the biometry alone, and that stay in use
/// until the person moves them.
public enum KeyProtection: Equatable, Sendable {
    case faceID
    case touchID
    case faceIDOrPasscode
    case touchIDOrPasscode
    case passcode
    case touchIDOrPassword

    public var kind: KeyKind {
        switch self {
        case .faceID, .touchID: .biometryAlone
        case .faceIDOrPasscode, .touchIDOrPasscode, .passcode: .passcode
        case .touchIDOrPassword: .mac
        }
    }

    /// The protection of a key of `kind` on a device whose biometry is `biometry`.
    public static func of(_ kind: KeyKind, biometry: Biometry) -> KeyProtection {
        switch (kind, biometry) {
        case (.mac, _): .touchIDOrPassword
        case (.passcode, .faceID): .faceIDOrPasscode
        case (.passcode, .touchID): .touchIDOrPasscode
        case (.passcode, .none): .passcode
        case (.biometryAlone, .touchID): .touchID
        case (.biometryAlone, _): .faceID
        }
    }
}

/// A key that was in use on this device and is not in the Keychain now: it went with the passcode, or the app was restored to another phone or a Mac was migrated.
public struct KeyGone: Equatable, Sendable {
    /// The code of the key that was here, which the node still lists as a device of the person.
    public let previousCode: String

    public init(previousCode: String) { self.previousCode = previousCode }
}

/// Where the app keeps, outside the Keychain, which key it last used for a home node: the public key only, which is no secret. A key goes
/// with the passcode, or does not follow a restore to another phone, and without this note the app could not tell that from a first launch.
public protocol KeyNoteStorage: Sendable {
    func read(host: String) -> String?
    func write(_ publicKey: String, host: String)
    func forget(host: String)
}

/// A storage that keeps nothing, for a loader that has no note (a first launch is then all that is ever seen).
public struct NoKeyNotes: KeyNoteStorage {
    public init() {}
    public func read(host: String) -> String? { nil }
    public func write(_ publicKey: String, host: String) {}
    public func forget(host: String) {}
}
