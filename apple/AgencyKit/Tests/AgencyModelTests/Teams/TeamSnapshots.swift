@testable import AgencyAPI
@testable import AgencyModel
import Foundation

/// Team snapshots for tests, built from the node's answer with the people this test needs.
enum TeamSnapshots {
    static func person(_ id: String, _ state: String, status: String = "") -> [String: Any] {
        ["id": id, "label": id, "kind": "agent", "role": "member", "state": state, "status": status, "holding": [String]()]
    }

    static func snapshot(
        org: String = "acme", team: String = "app", people: [[String: Any]] = [], work: [[String: Any]] = [],
        viewer: String? = "owner", mine: [String] = [], source: [String: Any] = ["kind": "local"]
    ) -> TeamSnapshot {
        let view: [String: Any] = [
            "org": org, "team": team, "label": team, "generatedAt": "2026-11-24T12:00:00Z",
            "people": people, "requests": [[String: Any]](), "work": work, "epics": [[String: Any]](),
        ]
        var body: [String: Any] = ["view": view, "mine": mine, "waitingOnViewer": [String](), "source": source]
        if let viewer { body["viewer"] = viewer }
        return try! JSONDecoder().decode(TeamSnapshot.self, from: JSONSerialization.data(withJSONObject: body))
    }
}
