import AgencyModel
import Foundation

/// Whether the owner is asked to confirm before deciding, kept in this app's defaults on this device and never sent. It is the device's, not a home node's, so it is
/// not removed when a node is forgotten.
struct DecisionConfirmationDefaults: DecisionConfirmationStorage {
    private static let key = "agency.decisions.confirm"

    func load() -> Bool? {
        UserDefaults.standard.object(forKey: Self.key) as? Bool
    }

    func save(_ isRequired: Bool) {
        UserDefaults.standard.set(isRequired, forKey: Self.key)
    }
}
