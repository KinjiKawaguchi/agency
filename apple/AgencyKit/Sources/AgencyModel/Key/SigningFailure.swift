import Foundation

/// What the person does once a locked Face ID is back: a message that was being sent is sent again; a change of devices is tried again.
public enum SigningRetry: Equatable, Sendable {
    case send, tryAgain

    var words: String {
        switch self {
        case .send: "もう一度送ってください。"
        case .tryAgain: "もう一度試してください。"
        }
    }
}

/// Why the device key did not sign, as the signer says it to the screens: the system's own error is mapped once, at the signer, so that no screen shows the system's words or
/// takes a cancelled confirmation for a failure.
public enum SigningFailure: Error, Equatable, Sendable {
    /// The confirmation was cancelled, by the owner, by the system (another app came in front) or by the app. It is not a failure: nothing is said, and what was written stays.
    case cancelled
    /// Face ID or Touch ID is locked until the passcode of the device has been entered.
    case biometryLocked(Biometry, Device)
    /// Anything else the system said: the app says that it could not sign, in its own words.
    case other

    public enum Biometry: Equatable, Sendable {
        case faceID, touchID

        public var name: String {
            switch self {
            case .faceID: "Face ID"
            case .touchID: "Touch ID"
            }
        }
    }

    public enum Device: Equatable, Sendable {
        case iPhone, iPad

        public var name: String {
            switch self {
            case .iPhone: "iPhone"
            case .iPad: "iPad"
            }
        }
    }

    /// The system's error as it comes from the key, by its domain and code (`LAError`: the cancels are -2, -4 and -9, the lockout -8; a Keychain prompt the owner dismissed is
    /// -128 of the OSStatus domain). Any other pair is `other`.
    public init(domain: String, code: Int, biometry: Biometry, device: Device) {
        switch (domain, code) {
        case (Self.localAuthenticationDomain, -2), (Self.localAuthenticationDomain, -4), (Self.localAuthenticationDomain, -9), (NSOSStatusErrorDomain, -128):
            self = .cancelled
        case (Self.localAuthenticationDomain, -8):
            self = .biometryLocked(biometry, device)
        default:
            self = .other
        }
    }

    static let localAuthenticationDomain = "com.apple.LocalAuthentication"

    /// What a screen says of it, or `nil` when a cancelled confirmation says nothing. `retry` ends the sentence of a lock: what the person does once Face ID is back.
    public func words(retry: SigningRetry = .send) -> String? {
        switch self {
        case .cancelled: nil
        case .biometryLocked(let biometry, let device): Ja.Failure.biometryLocked(biometry: biometry.name, device: device.name, retry: retry)
        case .other: Ja.Failure.couldNotSign
        }
    }

    /// What a screen says of it for a message or a decision that was being sent.
    public var words: String? { words() }

    /// Whether `error` is a cancelled confirmation, which no screen shows.
    public static func isCancelled(_ error: Error) -> Bool {
        (error as? SigningFailure) == .cancelled
    }
}
