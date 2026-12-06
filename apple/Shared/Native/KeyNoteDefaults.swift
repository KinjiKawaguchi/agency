import AgencyModel
import Foundation

/// Which key this app last used for a home node, kept in the app's defaults, outside the Keychain: the public key only, which is no secret. A key
/// goes when the passcode does, and does not follow a restore to another phone, and this is what tells that from a first launch.
struct KeyNoteDefaults: KeyNoteStorage {
    private func name(_ host: String) -> String { "keyNote.\(host)" }

    func read(host: String) -> String? { UserDefaults.standard.string(forKey: name(host)) }

    func write(_ publicKey: String, host: String) { UserDefaults.standard.set(publicKey, forKey: name(host)) }

    func forget(host: String) { UserDefaults.standard.removeObject(forKey: name(host)) }
}
