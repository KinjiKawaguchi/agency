import AgencyAPI
import AgencyProtocol
import Foundation
import Observation

/// Where the change of who may write to a team's agents goes: the home node's Client API. `NodeClient` is the real one.
public protocol TalkCustodySource: Sendable {
    /// What the node says of itself, for the capability `talkCustodyChanges`.
    func about() async throws -> About
    /// Who the viewer is and what the root's node holds for them to sign (`rootChanges`).
    func me() async throws -> Me
    func setTalkCustody(org: String, team: String, custody: [Custody]) async throws -> TalkCustodyAnswer
}

extension NodeClient: TalkCustodySource {}

/// The owner's say in who may write to a team's agents (`web/src/pages/org-chart/ui/tabs/state/talk/OwnerTalkCustody.tsx`): who sees it, what waits for the owner's signature, and what the node
/// answered to the last change. Only the owner on the node that holds the org's root key sees it, on a node that lists `talkCustodyChanges`. The setting shown is the org chart's; what
/// was asked for is never shown as made.
@MainActor
@Observable
public final class TalkCustodyStore {
    /// What the section of an org's teams shows.
    public enum Standing: Equatable, Sendable {
        case loading
        /// The first read failed, with why.
        case unreadable(String)
        /// Not the owner, or a node that does not take the change.
        case hidden
        case shown
    }

    struct Entry: Equatable {
        var isOwner = false
        var held: [RootChangeRef] = []
        /// The number of the read that said this.
        var read = 0
    }

    /// A change the node held, until a read of the desk that started after its answer.
    private struct Sent {
        let letsBrowsers: Bool
        let after: Int
    }

    private(set) var entries: [String: Entry] = [:]
    public private(set) var failures: [String: String] = [:]
    public private(set) var sending: Set<String> = []
    /// The `org/team` keys whose change the node refused to take from this viewer (403, 404): the button stays off.
    public private(set) var refused: Set<String> = []
    private var readFailures: [String: String] = [:]
    private var sent: [String: Sent] = [:]
    /// The orgs the node said no to, which are not read again.
    @ObservationIgnored private var denied: Set<String> = []
    @ObservationIgnored private var reading: Set<String> = []
    @ObservationIgnored private var readsStarted = 0
    @ObservationIgnored private let source: any TalkCustodySource

    public init(source: any TalkCustodySource) {
        self.source = source
    }

    static func key(_ org: String, _ team: String) -> String { "\(org)/\(team)" }

    public func standing(org: String) -> Standing {
        if let entry = entries[org] { return entry.isOwner ? .shown : .hidden }
        return readFailures[org].map(Standing.unreadable) ?? .loading
    }

    /// Reads what the node says of the viewer and of the changes it holds. A read already running for the org is not repeated.
    public func refresh(org: String) async {
        guard !denied.contains(org), reading.insert(org).inserted else { return }
        defer { reading.remove(org) }
        readsStarted += 1
        let number = readsStarted
        do {
            guard try await source.about().has(.talkCustodyChanges) else { return deny(org) }
            let me = try await source.me()
            let isOwner = me.guest == nil && me.orgs.contains { $0.id == org && $0.isRoot }
            let held = me.rootChanges.filter { $0.org == org && $0.kind == "setTalkCustody" }
            entries[org] = Entry(isOwner: isOwner, held: held, read: number)
            readFailures[org] = nil
            // A team whose change the node holds was taken: a failure said of it, for an answer that was lost, is over.
            for team in held.compactMap(\.team) { failures[Self.key(org, team)] = nil }
        } catch NodeError.http(let status, _) where status == 403 || status == 404 {
            deny(org)
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing.
        } catch {
            // What was known stays; a first read that failed is said.
            if entries[org] == nil { readFailures[org] = DeskStore.reason(error) }
        }
    }

    private func deny(_ org: String) {
        denied.insert(org)
        entries[org] = Entry()
    }

    /// Whether the change of the team that waits for the owner's signature lets browsers write; `nil` when none waits. The newest one the node holds, and until the desk has been read
    /// again the one just sent.
    public func waiting(org: String, team: String) -> Bool? {
        if let held = entries[org]?.held.last(where: { $0.team == team }) { return held.custody?.contains(Custody.browser.rawValue) == true }
        guard let sent = sent[Self.key(org, team)], let entry = entries[org], entry.read <= sent.after else { return nil }
        return sent.letsBrowsers
    }

    public func isSending(org: String, team: String) -> Bool { sending.contains(Self.key(org, team)) }
    public func isRefused(org: String, team: String) -> Bool { refused.contains(Self.key(org, team)) }
    public func failure(org: String, team: String) -> String? { failures[Self.key(org, team)] }

    /// Asks for browsers to write too, or for the hardware only. Returns what the node answered; `nil` when nothing was taken. A change is never sent twice at once.
    @discardableResult
    public func send(org: String, team: String, letsBrowsers: Bool) async -> TalkCustodyAnswer? {
        let key = Self.key(org, team)
        guard !refused.contains(key), sending.insert(key).inserted else { return nil }
        defer { sending.remove(key) }
        failures[key] = nil
        do {
            let answer = try await source.setTalkCustody(org: org, team: team, custody: letsBrowsers ? [.hardware, .browser] : [.hardware])
            if case .held = answer { sent[key] = Sent(letsBrowsers: letsBrowsers, after: readsStarted) } else { sent[key] = nil }
            return answer
        } catch where DeskStore.isCancelled(error) {
            return nil
        } catch {
            failures[key] = Self.words(of: error)
            if case NodeError.http(let status, _) = error, status == 403 || status == 404 { refused.insert(key) }
            return nil
        }
    }

    /// The words of a change that failed: for a node that is busy, that it can be asked again; else that nothing changed, with the node's answer.
    static func words(of error: any Error) -> String {
        switch error {
        case NodeError.http(503, _), NodeError.busy(503, _, _): Ja.TalkCustody.busy
        default: Ja.TalkCustody.notChanged + WriteFailure.tail(of: error)
        }
    }
}
