import AgencyModel
import Foundation

/// What was written to an agent and not sent, kept in this app's defaults for each home node, a draft for each conversation.
struct TalkDraftDefaults: TalkDraftStorage {
    private let key: String

    private static func key(host: String) -> String { "agency.talk.drafts.\(host)" }

    /// Removes what this device kept for the home node at `host`.
    static func forget(host: String) { UserDefaults.standard.removeObject(forKey: key(host: host)) }

    init(host: String) {
        key = Self.key(host: host)
    }

    func load(_ key: String) -> String {
        stored[key] ?? ""
    }

    func save(_ text: String, for key: String) {
        var drafts = stored
        drafts[key] = text.isEmpty ? nil : text
        if drafts.isEmpty {
            UserDefaults.standard.removeObject(forKey: self.key)
        } else {
            UserDefaults.standard.set(drafts, forKey: self.key)
        }
    }

    private var stored: [String: String] { UserDefaults.standard.dictionary(forKey: key) as? [String: String] ?? [:] }
}
