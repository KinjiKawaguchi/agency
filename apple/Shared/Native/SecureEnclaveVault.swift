import AgencyModel
import AgencyProtocol
import Foundation
import os

/// This device's key store: the Keychain's handle, and the Secure Enclave key it opens. The loader (`KeyLoader`) decides what a failure
/// means; this only reports what happened and never replaces a handle.
struct SecureEnclaveVault: KeyVault {
    static let logger = Logger(subsystem: "agency.app", category: "key")

    /// The loader the app uses: a key that cannot be used is written to the log with the reason (a status and its message, never a key).
    static var loader: KeyLoader {
        KeyLoader(vault: SecureEnclaveVault(), record: { logger.error("\($0, privacy: .public)") }, notes: KeyNoteDefaults())
    }

    func readHandle(host: String) -> KeyHandleRead {
        do {
            return try SecureEnclaveSigner.storedHandle(host: host).map { KeyHandleRead.found($0.handle, $0.protection) } ?? .notFound
        } catch let failure as KeychainError {
            return .failed(reason: failure.description, isTransient: KeychainFailure.isTransient(status: failure.status))
        } catch {
            return .failed(reason: "\(error)", isTransient: false)
        }
    }

    var madeProtection: KeyProtection { SecureEnclaveSigner.made }

    func open(_ handle: Data, protection: KeyProtection) throws -> any DeviceSigner {
        try SecureEnclaveSigner(handle: handle, protection: protection)
    }

    func create(host: String) throws -> any DeviceSigner {
        try SecureEnclaveSigner.create(host: host)
    }
}

extension SecureEnclaveVault: KeyMoveVault {
    func stageNewKey(host: String) throws -> any DeviceSigner { try SecureEnclaveSigner.stage(host: host) }

    func promoteStagedKey(host: String) throws { try SecureEnclaveSigner.promoteStaged(host: host) }

    func deleteEarlierKey(host: String) throws { try SecureEnclaveSigner.deleteEarlier(host: host) }
}
