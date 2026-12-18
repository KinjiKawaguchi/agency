import AgencyAPI
import Foundation
import Observation

/// Where the org's history is read from: the home node's Client API. `NodeClient` is the real one.
public protocol OrgHistorySource: Sendable {
    func me() async throws -> Me
    func orgHistory(org: String, after: Int?) async throws -> OrgHistoryAnswer
}

extension NodeClient: OrgHistorySource {}

/// The versions of one org the node keeps.
public struct OrgHistory: Equatable, Sendable, Identifiable {
    public let org: String
    public let orgLabel: String
    /// Every version the node listed, oldest first, as the node gives them.
    public let entries: [HistoryEntry]

    public var id: String { org }

    /// The newest version the node listed; none when it keeps none.
    public var latest: Int? { entries.last?.version }

    /// The versions as the screen lists them, newest first, as the web and Android do.
    public var newestFirst: [HistoryEntry] { entries.reversed() }

    public init(org: String, orgLabel: String, entries: [HistoryEntry]) {
        self.org = org
        self.orgLabel = orgLabel
        self.entries = entries
    }
}

/// What an org's read came to: nothing yet, the node's answer, or a failure.
public typealias OrgHistoryReading = Reading<OrgHistory, String>

/// The change history of the orgs whose root this node holds, for the settings' row 組織の変更履歴. Like `OrgPeopleStore`, it is the owner's: an org the node refuses (403) or does not
/// serve (404) is left out with no word, nothing is offered before the first read, and a failed refresh leaves what was shown.
///
/// The node answers a page of versions, oldest first, and says when later ones were left out; the pages are read one after the other until none is left, so that the newest version,
/// which the screen puts first, is the node's newest.
@MainActor
@Observable
public final class OrgHistoryStore {
    /// The pages one org's history is read in at most: a node that keeps asking for more is not read for ever.
    public static let mostPages = 25

    public private(set) var readings: [OrgHistoryReading] = []
    @ObservationIgnored private var byOrg: [String: OrgHistoryReading] = [:]
    @ObservationIgnored private let source: any OrgHistorySource

    public init(source: any OrgHistorySource) {
        self.source = source
    }

    /// Whether any org is the viewer's to read: the row is drawn only then.
    public var isOffered: Bool { !readings.isEmpty }

    /// Asks the node who the viewer is, then reads the history of the orgs it holds the root of. An account that cannot be read leaves what is shown as it is.
    public func refresh() async {
        guard let me = try? await source.me() else { return }
        await refresh(orgs: me.orgs)
    }

    func refresh(orgs candidates: [OrgRef]) async {
        var offered: [String] = []
        var latest = byOrg
        for candidate in candidates where candidate.isRoot {
            switch await read(candidate) {
            case .cancelled: return
            case .notTheViewers: latest[candidate.id] = nil
            case .reading(let reading):
                offered.append(candidate.id)
                // What is on screen for an org stays when a refresh fails.
                if latest[candidate.id]?.whole != nil, reading.whole == nil { continue }
                latest[candidate.id] = reading
            }
        }
        byOrg = latest
        readings = offered.compactMap { latest[$0] }
    }

    private enum Outcome {
        case cancelled
        case notTheViewers
        case reading(OrgHistoryReading)
    }

    private func read(_ candidate: OrgRef) async -> Outcome {
        do {
            var entries: [HistoryEntry] = []
            var after: Int?
            for _ in 0..<Self.mostPages {
                let page = try await source.orgHistory(org: candidate.id, after: after)
                entries += page.entries
                guard page.hasMore, let last = page.entries.last?.version, last != after else { break }
                after = last
            }
            return .reading(.complete(OrgHistory(org: candidate.id, orgLabel: candidate.label, entries: entries)))
        } catch NodeError.http(403, _) {
            return .notTheViewers
        } catch NodeError.http(404, _) {
            return .notTheViewers
        } catch NodeError.http(503, _) {
            return .reading(.unreadable(failures: [ReadFailure(why: Self.noReason)]))
        } catch NodeError.unreadable {
            return .reading(.unreadable(failures: [ReadFailure(why: Self.noReason)]))
        } catch where DeskStore.isCancelled(error) {
            return .cancelled
        } catch {
            return .reading(.unreadable(failures: [ReadFailure(why: DeskStore.reason(error))]))
        }
    }

    /// The reason of an unreadable read whose reasons are not said: the node could not answer (503, or an answer that cannot be read), which is said plainly.
    public static let noReason = ""
}
