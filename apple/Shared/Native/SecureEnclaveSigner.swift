import AgencyModel
import AgencyProtocol
import CryptoKit
import Foundation
import LocalAuthentication
import Security
#if os(iOS)
import UIKit
#endif

enum SecureEnclaveError: Error, CustomStringConvertible {
    case unavailable
    case accessControl(String)
    /// A different key is already kept where the staged one is to go.
    case otherKeyKept

    var description: String {
        switch self {
        case .otherKeyKept: Ja.Key.Move.otherKeyKept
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

    /// What a key of this kind asks of the person for each signature (`KeyKind.confirmation` decides which; this only names the system's flags).
    private static func confirmation(of kind: KeyKind) -> SecAccessControlCreateFlags {
        switch kind.confirmation {
        case .currentBiometrySet: [.privateKeyUsage, .biometryCurrentSet]
        case .presence: [.privateKeyUsage, .userPresence]
        }
    }

    /// When the key can be used, and what removes it: a key that takes the passcode is gone when the passcode is (`KeyKind.isDestroyedWithPasscode`).
    private static func accessible(_ kind: KeyKind) -> CFString {
        kind.isDestroyedWithPasscode ? kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly : kSecAttrAccessibleWhenUnlockedThisDeviceOnly
    }

    /// The keys of a home node, in the order they are looked for (`KeyKind.lookOrder`): a key made to take the passcode, then one that takes the biometry alone.
    private static let lookedFor: [KeyKind] = {
        #if os(macOS)
        KeyKind.lookOrder(isMac: true)
        #else
        KeyKind.lookOrder(isMac: false)
        #endif
    }()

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
        let protection = made
        let kind = protection.kind
        let key = try makeKey(of: kind)
        try service.add(key.dataRepresentation, account: kind.account(host: host), accessible: accessible(kind))
        return try SecureEnclaveSigner(handle: key.dataRepresentation, protection: protection)
    }

    /// A new key in the Secure Enclave with what a key of this kind asks of the person.
    private static func makeKey(of kind: KeyKind) throws -> SecureEnclave.P256.Signing.PrivateKey {
        guard SecureEnclave.isAvailable else { throw SecureEnclaveError.unavailable }
        var error: Unmanaged<CFError>?
        guard let control = SecAccessControlCreateWithFlags(
            nil, accessible(kind), confirmation(of: kind), &error
        ) else {
            throw SecureEnclaveError.accessControl(error?.takeRetainedValue().localizedDescription ?? Ja.Failure.unknownReason)
        }
        return try SecureEnclave.P256.Signing.PrivateKey(accessControl: control)
    }

    /// Where a key that is made to replace the one in use waits, where `storedHandle` does not look, until the node lists it.
    private static func stagedAccount(host: String) -> String { "staged-key.\(host)" }

    /// The key that replaces the one in use, of the kind made now. One staged by an earlier try is the one returned, so that a try that stopped is finished and no
    /// second key is asked to be added.
    static func stage(host: String) throws -> SecureEnclaveSigner {
        let protection = made
        if let handle = try service.read(account: stagedAccount(host: host)) { return try SecureEnclaveSigner(handle: handle, protection: protection) }
        let key = try makeKey(of: protection.kind)
        try service.add(key.dataRepresentation, account: stagedAccount(host: host), accessible: accessible(protection.kind))
        return try SecureEnclaveSigner(handle: key.dataRepresentation, protection: protection)
    }

    /// Makes the staged key the one in use: its handle is kept under the kind's account, which the loader looks at first, and the staged one goes. It never replaces
    /// a handle that is kept there; one that is the same is a try that stopped after keeping it.
    static func promoteStaged(host: String) throws {
        guard let handle = try service.read(account: stagedAccount(host: host)) else { return }
        let kind = made.kind
        if let kept = try service.read(account: kind.account(host: host)) {
            guard kept == handle else { throw SecureEnclaveError.otherKeyKept }
        } else {
            try service.add(handle, account: kind.account(host: host), accessible: accessible(kind))
        }
        try service.delete(account: stagedAccount(host: host))
    }

    /// The public key of the earlier key's handle, while it is kept next to the key in use: the devices screen names the node's row of it. Reading a public key asks
    /// the person for nothing; `nil` when no such handle is kept or it cannot be read.
    static func earlierPublicKey(host: String) -> DevicePublicKey? {
        guard let handle = try? service.read(account: KeyKind.biometryAlone.account(host: host)),
              let key = try? SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: handle) else { return nil }
        return try? DevicePublicKey(p256X963: key.publicKey.x963Representation)
    }

    /// Deletes the earlier key's handle, the one of a key made to take the biometry alone.
    static func deleteEarlier(host: String) throws {
        try service.delete(account: KeyKind.biometryAlone.account(host: host))
    }

    /// What is kept for the home node `host`, and what the key asks of the person: `nil` only when nothing is kept under any account. A failure to read any of them throws.
    static func storedHandle(host: String) throws -> (handle: Data, protection: KeyProtection)? {
        for kind in lookedFor {
            if let handle = try service.read(account: kind.account(host: host)) { return (handle, .of(kind, biometry: .device)) }
        }
        return nil
    }

    /// Forgets the key of the home node `host`. The next session makes a new one, and the device is added again. A Keychain that refuses
    /// throws: the key is then still there, and the caller says so instead of going on as if it were gone.
    static func deleteKey(host: String) throws {
        for kind in lookedFor { try service.delete(account: kind.account(host: host)) }
        try service.delete(account: stagedAccount(host: host))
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
        let device = await Self.device()
        // The call waits for the person to confirm, so it runs off the main actor.
        return try await Task.detached(priority: .userInitiated) {
            let context = LAContext()
            context.localizedReason = reason
            do {
                let key = try SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: handle, authenticationContext: context)
                return try texts.map { try LowSSignature.sign($0, with: key) }
            } catch {
                // The kind of biometry is known to the context only after it has been asked.
                _ = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil)
                throw Self.failure(of: error, biometry: context.biometryType == .touchID ? .touchID : .faceID, device: device)
            }
        }.value
    }

    /// The system's error mapped once, here: a cancelled confirmation is no failure, a locked Face ID says what to do, and the system's own words are never shown.
    private static func failure(of error: Error, biometry: SigningFailure.Biometry, device: SigningFailure.Device) -> SigningFailure {
        let error = error as NSError
        return SigningFailure(domain: error.domain, code: error.code, biometry: biometry, device: device)
    }

    /// Which kind of device this is, for the words that name it; read on the main actor, where the device is asked.
    @MainActor
    private static func device() -> SigningFailure.Device {
        #if os(iOS)
        UIDevice.current.userInterfaceIdiom == .pad ? .iPad : .iPhone
        #else
        .iPhone
        #endif
    }
}
