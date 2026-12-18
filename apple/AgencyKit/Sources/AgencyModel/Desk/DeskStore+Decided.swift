import AgencyAPI
import Foundation

extension DeskStore {
    /// Reads one recent decision with the request it answered, to show what was decided.
    public func readDecision(id: String) async -> DecidedReading {
        do {
            let entry = try await source.decision(id: id)
            let loaded = teams.first { $0.view.org == entry.org && $0.view.team == entry.team }
            return .read(DecidedRequest(entry: entry, loaded: loaded))
        } catch NodeError.http(status: 404, _) {
            return .missing
        } catch {
            return .unreadable(Self.reason(error))
        }
    }
}
