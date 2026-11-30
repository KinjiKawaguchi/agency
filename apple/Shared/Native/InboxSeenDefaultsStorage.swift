import AgencyModel
import Foundation

/// How many replies of each request the owner has seen, kept in this app's defaults per home node.
struct InboxSeenDefaultsStorage: InboxSeenStorage {
    private let key: String

    private static func key(host: String) -> String { "agency.inbox.seen.\(host)" }

    /// Removes what this device kept for the home node at `host`.
    static func forget(host: String) { UserDefaults.standard.removeObject(forKey: key(host: host)) }

    init(host: String) {
        key = Self.key(host: host)
    }

    func load() -> [String: Int] {
        UserDefaults.standard.data(forKey: key).flatMap { try? JSONDecoder().decode([String: Int].self, from: $0) } ?? [:]
    }

    func save(_ seen: [String: Int]) {
        if seen.isEmpty {
            UserDefaults.standard.removeObject(forKey: key)
        } else if let data = try? JSONEncoder().encode(seen) {
            UserDefaults.standard.set(data, forKey: key)
        }
    }
}
