import AgencyModel
import AgencyProtocol
import CryptoKit
import Foundation
import LocalAuthentication
import Security

enum SecureEnclaveError: Error, CustomStringConvertible {
    case unavailable
    case accessControl(String)

    var description: String {
        switch self {
        case .unavailable: Ja.Failure.noSecureEnclave
        case .accessControl(let reason): Ja.Failure.keyProtectionNotSet(reason)
        }
    }
}

/// This device's key: a P-256 key made inside the Secure Enclave, which no process can read, and which signs
/// only after the person confirms each signature, with Face ID or Touch ID or else the device's passcode or the
/// Mac's password (`.userPresence`): a device may have no biometric, a biometric that is locked out needs another
/// way, and with the passcode as an alternative, tying the key to the current set of faces or fingers would protect
/// nothing. **The key says where it is kept, not who may use it**: whoever has the device and knows its passcode can sign.
/// On the iPhone and iPad the key is also destroyed when the passcode is removed (`kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly`),
/// since without a passcode `.userPresence` would confirm nothing. A key made to take Face ID alone (`.biometryCurrentSet`, the
/// current set of faces: adding or removing one destroys it) stays in use, under its own account, until the person moves it.
/// The Keychain keeps an opaque handle to the key, not the key.
///
/// There is one key for each home node: a node is a separate account, and its key never signs for another.
struct SecureEnclaveSigner: DeviceSigner {
    private static let service = KeychainStore(service: "agency.device-key")

    /// What a key made now asks of the person for each signature.
    static var made: KeyProtection { .platform }

    /// What a key of this kind asks of the person for each signature.
    private static func confirmation(of protection: KeyProtection) -> SecAccessControlCreateFlags {
        switch protection {
        case .faceID: [.privateKeyUsage, .biometryCurrentSet]
        case .faceIDOrPasscode, .touchIDOrPassword: [.privateKeyUsage, .userPresence]
        }
    }

    /// When the key can be used, and what removes it: a key that takes the passcode is gone when the passcode is.
    private static func accessible(_ protection: KeyProtection) -> CFString {
        protection == .faceIDOrPasscode ? kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly : kSecAttrAccessibleWhenUnlockedThisDeviceOnly
    }

    /// The keys of a home node, in the order they are looked for: a key made to take the passcode, then one that takes Face ID alone. The Mac's key is the latter's account.
    private static let lookedFor: [KeyProtection] = {
        #if os(macOS)
        [.touchIDOrPassword]
        #else
        [.faceIDOrPasscode, .faceID]
        #endif
    }()

    private static func account(for host: String, _ protection: KeyProtection) -> String {
        protection == .faceIDOrPasscode ? "passcode-key.\(host)" : "device-key.\(host)"
    }

    private let handle: Data
    /// What this key asks of the person for each signature.
    let protection: KeyProtection
    let publicKey: DevicePublicKey

    /// The key was made inside the Secure Enclave, of the iPhone and of the Mac app alike, and no process can read it. The claim is made from the very key
    /// this signer signs with (`init(handle:)`), the only way to make `hardware`.
    let custody: DeviceKeyCustody

    /// Makes a key for the home node `host` and keeps its handle. It never replaces a handle that is kept: the Keychain refuses to add one
    /// where there is one (`KeychainStore.add`), and what to do about a key that exists and cannot be used is the person's to choose.
    static func create(host: String) throws -> SecureEnclaveSigner {
        guard SecureEnclave.isAvailable else { throw SecureEnclaveError.unavailable }
        let protection = made
        var error: Unmanaged<CFError>?
        guard let control = SecAccessControlCreateWithFlags(
            nil, accessible(protection), confirmation(of: protection), &error
        ) else {
            throw SecureEnclaveError.accessControl(error?.takeRetainedValue().localizedDescription ?? Ja.Failure.unknownReason)
        }
        let key = try SecureEnclave.P256.Signing.PrivateKey(accessControl: control)
        try service.add(key.dataRepresentation, account: account(for: host, protection), accessible: accessible(protection))
        return try SecureEnclaveSigner(handle: key.dataRepresentation, protection: protection)
    }

    /// What is kept for the home node `host`, and what the key asks of the person: `nil` only when nothing is kept under any account. A failure to read any of them throws.
    static func storedHandle(host: String) throws -> (handle: Data, protection: KeyProtection)? {
        for protection in lookedFor {
            if let handle = try service.read(account: account(for: host, protection)) { return (handle, protection) }
        }
        return nil
    }

    /// Forgets the key of the home node `host`. The next session makes a new one, and the device is added again. A Keychain that refuses
    /// throws: the key is then still there, and the caller says so instead of going on as if it were gone.
    static func deleteKey(host: String) throws {
        for protection in lookedFor { try service.delete(account: account(for: host, protection)) }
    }

    init(handle: Data, protection: KeyProtection) throws {
        let key = try SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: handle)
        self.handle = handle
        self.protection = protection
        publicKey = try DevicePublicKey(p256X963: key.publicKey.x963Representation)
        custody = .hardware(of: key)
    }

    func sign(_ text: Data, reason: String) async throws -> Data {
        try await signEach([text], reason: reason)[0]
    }

    /// One `LAContext` for all of them: the person confirms once, and the key is used again with what that confirmation allowed. No earlier unlock
    /// stands in for the confirmation: a signature that is asked for shows the sheet.
    func signEach(_ texts: [Data], reason: String) async throws -> [Data] {
        let handle = handle
        // The call waits for the person to confirm, so it runs off the main actor.
        return try await Task.detached(priority: .userInitiated) {
            let context = LAContext()
            context.localizedReason = reason
            let key = try SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: handle, authenticationContext: context)
            return try texts.map { try LowSSignature.sign($0, with: key) }
        }.value
    }
}
