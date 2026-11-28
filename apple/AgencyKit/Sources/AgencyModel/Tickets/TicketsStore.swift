import AgencyAPI
import Foundation
import Observation

/// Where the screen of all the work reads from: the home node's Client API. `NodeClient` is the real one.
public protocol TicketsSource: Sendable {
    func me() async throws -> Me
    /// What the node says of itself, for the capability `tickets`.
    func about() async throws -> About
    func orgTickets(org: String) async throws -> OrgTicketsAnswer
}

extension NodeClient: TicketsSource {}

/// One org's tickets as the screen draws them.
public struct OrgTickets: Equatable, Identifiable, Sendable {
    public let id: String
    public let label: String
    public let answer: OrgTicketsAnswer

    public init(id: String, label: String, answer: OrgTicketsAnswer) {
        self.id = id
        self.label = label
        self.answer = answer
    }

    /// The epics that still have work, by effective priority.
    public var openEpics: [Grouped<TicketEpic>] {
        TicketsOrder.grouped(TicketsOrder.split(TicketsOrder.epics(of: answer)).open) { $0.ticket.effectivePriority }
    }

    /// The epics that are finished, in the order the node gave: the screen folds them after the groups.
    public var finishedEpics: [Placed<TicketEpic>] {
        TicketsOrder.split(TicketsOrder.epics(of: answer)).finished
    }

    /// The tickets in no epic, by effective priority.
    public var withoutEpic: [Grouped<Ticket>] {
        TicketsOrder.grouped(TicketsOrder.withoutEpic(of: answer)) { $0.effectivePriority }
    }

    /// Whether no team reported anything: no epic, finished or not, and no ticket in no epic.
    public var isEmpty: Bool { answer.teams.allSatisfy { $0.epics.isEmpty && $0.withoutEpic.isEmpty } }
}

/// The owner's screen of all the work: every epic with its children and every ticket in no epic, in the order work is handed out.
///
/// Only the owner reads it: the node lists the capability `tickets` when it serves it, a node that does not is not asked, and for one
/// that does the owner's read is the test (403 for anyone else, 404 for an org that is not theirs). The screen is offered (`isAvailable`)
/// only once a read worked; a read that failed (a node that is down) does not take it away.
@MainActor
@Observable
public final class TicketsStore {
    public enum Loading: Equatable, Sendable {
        case idle
        case loading
        case loaded
        case failed(String)
    }

    public private(set) var loading: Loading = .idle
    /// The Access session ended: the sign-in has to run again before anything else works.
    public private(set) var needsSignIn = false
    /// The orgs the owner reads the tickets of, in the account's order.
    public private(set) var orgs: [OrgTickets] = []
    /// Whether a read has finished at least once. Set once and never reset: a refresh under way or a failed one does not make the screen
    /// unread again.
    public private(set) var hasAnswered = false
    /// Whether the node has let the owner read the tickets of at least one org. Not while it loads, not on a refusal, not when the node
    /// does not list the capability, and not when the read failed before it ever worked.
    public private(set) var isAvailable = false

    @ObservationIgnored private let source: any TicketsSource
    @ObservationIgnored private let retry: RetryPolicy

    public init(source: any TicketsSource, retry: RetryPolicy = .standard) {
        self.source = source
        self.retry = retry
    }

    // MARK: Reading

    public func refresh() async {
        let before = loading
        loading = .loading
        do {
            let (source, retry) = (source, retry)
            let me = try await source.me()
            needsSignIn = false
            let about = try await retry.run { try await source.about() }
            guard about.capabilities.contains("tickets") else {
                finish(with: [], failure: nil)
                return
            }
            let results = await withTaskGroup(of: (Int, OrgRead).self) { group in
                for (index, org) in me.orgs.enumerated() {
                    group.addTask { (index, await Self.read(org, source: source, retry: retry)) }
                }
                var found: [(Int, OrgRead)] = []
                for await result in group { found.append(result) }
                return found.sorted { $0.0 < $1.0 }.map(\.1)
            }
            apply(results, before: before)
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
            loading = .failed(Ja.Desk.signInEnded)
        } catch is CancellationError {
            // A read that was cancelled says nothing: what was there stays.
            loading = before
        } catch {
            loading = .failed(DeskStore.reason(error))
        }
    }

    private enum OrgRead: Sendable {
        case answer(OrgTickets)
        /// The owner may not read it (403), or the org is not one the node can answer (404): nothing to show, and no word of it.
        case refused
        case failed(String)
        /// The Access session ended while the org was read.
        case signInEnded
        case cancelled
    }

    private static func read(_ org: OrgRef, source: any TicketsSource, retry: RetryPolicy) async -> OrgRead {
        let id = org.id
        do {
            let answer = try await retry.run { try await source.orgTickets(org: id) }
            return .answer(OrgTickets(id: id, label: org.label, answer: answer))
        } catch NodeError.http(403, _), NodeError.http(404, _) {
            return .refused
        } catch is CancellationError {
            return .cancelled
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            return .signInEnded
        } catch {
            return .failed(DeskStore.reason(error))
        }
    }

    private func apply(_ results: [OrgRead], before: Loading) {
        var answers: [OrgTickets] = []
        var failure: String?
        for result in results {
            switch result {
            case .answer(let tickets): answers.append(tickets)
            case .refused: break
            case .failed(let reason): failure = failure ?? reason
            case .signInEnded:
                needsSignIn = true
                loading = .failed(Ja.Desk.signInEnded)
                return
            case .cancelled:
                loading = before
                return
            }
        }
        finish(with: answers, failure: failure)
    }

    /// Takes what was read. When nothing could be read and a read failed, what was there stays and the failure is said: an outage never
    /// empties a screen that worked.
    private func finish(with answers: [OrgTickets], failure: String?) {
        if let failure, answers.isEmpty {
            loading = .failed(failure)
            hasAnswered = true
            return
        }
        orgs = answers
        isAvailable = !answers.isEmpty
        hasAnswered = true
        loading = failure.map { .failed($0) } ?? .loaded
    }
}
