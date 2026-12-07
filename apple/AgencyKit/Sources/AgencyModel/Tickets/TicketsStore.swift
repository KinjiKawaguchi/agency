import AgencyAPI
import AgencyProtocol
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

/// One org's tickets as the screen draws them: what was last read of it, when, and why the last read failed when it did.
public struct OrgTickets: Equatable, Identifiable, Sendable {
    public let id: String
    public let label: String
    /// What was last read of the org; `nil` when it was never read.
    public let answer: OrgTicketsAnswer?
    /// When `answer` was read; `nil` when it was never read.
    public let readAt: Date?
    /// Why the last read of the org failed; `nil` when it was read at the last refresh.
    public let failure: String?

    public init(id: String, label: String, answer: OrgTicketsAnswer?, readAt: Date?, failure: String? = nil) {
        self.id = id
        self.label = label
        self.answer = answer
        self.readAt = readAt
        self.failure = failure
    }

    /// Read before, and not read again at the last refresh: the rows are the earlier ones, said with when they were read.
    public var isStale: Bool { answer != nil && failure != nil }

    /// What is said of the last read when it failed, in the glossary's words: why an org never read could not be, or that the rows are the earlier ones and when they were read; `nil`
    /// when it was read at the last refresh. The tasks page and the tasks tab of a unit say it alike.
    public var readNotice: String? {
        guard let failure else { return nil }
        guard let readAt, answer != nil else { return Ja.Tickets.unreadable(failure) }
        return Ja.Tickets.stale(readAt: JaFormat.dateTime(readAt), reason: failure)
    }
    /// Never read: nothing to draw but why.
    public var isUnreadable: Bool { answer == nil }

    private var epics: [Placed<TicketEpic>] { answer.map(TicketsOrder.epics(of:)) ?? [] }

    /// The epics that still have work, by effective priority.
    public var openEpics: [Grouped<TicketEpic>] {
        TicketsOrder.grouped(TicketsOrder.split(epics).open) { $0.ticket.effectivePriority }
    }

    /// The epics that are finished, in the order the node gave: the screen folds them after the groups.
    public var finishedEpics: [Placed<TicketEpic>] { TicketsOrder.split(epics).finished }

    /// The tickets in no epic, by effective priority.
    public var withoutEpic: [Grouped<Ticket>] {
        TicketsOrder.grouped(answer.map(TicketsOrder.withoutEpic(of:)) ?? []) { $0.effectivePriority }
    }

    /// Whether the node reported nothing: no epic, finished or not, and no ticket in no epic. An org never read is not empty: it is unread.
    public var isEmpty: Bool { answer.map { $0.teams.allSatisfy { $0.epics.isEmpty && $0.withoutEpic.isEmpty } } ?? false }
}

/// The owner's screen of all the work: every epic with its children and every ticket in no epic, in the order work is handed out.
///
/// Only the owner reads it: the node lists the capability `tickets` when it serves it, a node that does not is not asked, and for one
/// that does the owner's read is the test (403 for anyone else, 404 for an org that is not theirs). The screen is offered (`isAvailable`)
/// only once a read worked; a read that failed (a node that is down) does not take it away.
@MainActor
@Observable
public final class TicketsStore {
    /// The orgs the owner reads the tickets of, in the account's order: `loading` until the first read has answered, then the orgs. A refresh under way, a failed one or a cancelled one
    /// does not take them back (a failed one is the same orgs with `refreshFailed`), so a screen that was offered stays offered.
    public private(set) var read: Reading<[OrgTickets], String> = .loading
    /// Whether a read is under way now.
    public private(set) var isReading = false
    /// The Access session ended: the sign-in has to run again before anything else works.
    public private(set) var needsSignIn = false
    public var orgs: [OrgTickets] { read.whole ?? [] }
    /// What the screen draws for each org, worked out when the orgs are set and not each time the page's body is: an org with thousands of tickets would
    /// otherwise be sorted and worded again at every redraw.
    public private(set) var contents: [String: TicketsScreenContent] = [:]
    /// Whether a read has finished at least once: one in which an org was read, or in which every org refused. A first read that failed has not answered.
    public var hasRead: Bool { read.whole != nil }
    /// Why the last read failed, in words: it never worked, or it did and a refresh failed. `nil` when the last read worked.
    public var failureReason: String? {
        switch read {
        case .unreadable(let failures): failures.first?.why
        case .complete(_, let refreshFailed): refreshFailed
        case .loading, .partial: nil
        }
    }
    /// Whether the node has let the owner read the tickets of at least one org. Not while it loads, not on a refusal, not when the node
    /// does not list the capability, and not when the read failed before it ever worked.
    public private(set) var isAvailable = false
    /// Whether the owner may set a priority here: the node lists the capability `prioritize`, and this device can sign and keep a decision.
    public private(set) var canPrioritize = false
    /// Whether the node lists the capability `prioritize`, as its `about` said at the last read of it; `nil` while that has not been read, and when it could not be: not known is not no.
    public private(set) var listsPrioritize: Bool?
    /// Whether the owner may ask for a new task: the node lists the capability `createTicket`, and this device can sign and keep a decision. The places come with each team's tickets.
    public private(set) var canCreate = false
    /// Why the last pick of a priority was not sent, in words; `nil` when it was kept or none was made.
    public private(set) var priorityFailure: String?
    /// The ticket (`TicketLine.id`) that `priorityFailure` is about.
    public private(set) var priorityFailureTicket: String?
    /// The tickets (`TicketLine.id`) whose pick is being signed now.
    public private(set) var settingPriority: Set<String> = []

    @ObservationIgnored private let source: any TicketsSource
    @ObservationIgnored private let retry: RetryPolicy
    @ObservationIgnored private let now: @Sendable () -> Date
    @ObservationIgnored private let signer: (any DeskSigner)?
    @ObservationIgnored private let outbox: DecisionOutbox?

    /// - Parameters:
    ///   - signer: signs a pick of a priority with this device's key (Face ID). Without it, or without the outbox that keeps the signed
    ///     decision until the node has taken it, the screen only reads.
    /// How far each project moved, read beside the tickets for the tasks tab of a unit; `nil` where the app does not read it.
    public let progress: ProjectsProgressStore?

    public init(
        source: any TicketsSource, signer: (any DeskSigner)? = nil, outbox: DecisionOutbox? = nil, progress: ProjectsProgressStore? = nil, retry: RetryPolicy = .standard,
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.source = source
        self.progress = progress
        self.signer = signer
        self.outbox = outbox
        self.retry = retry
        self.now = now
    }

    private func setOrgs(_ next: [OrgTickets], refreshFailed: String? = nil) {
        read = .complete(next, refreshFailed: refreshFailed)
        contents = Dictionary(next.map { ($0.id, TicketsScreenContent($0)) }, uniquingKeysWith: { first, _ in first })
    }

    /// What the screen draws for `org`: the content worked out when it was read.
    public func content(of org: OrgTickets) -> TicketsScreenContent {
        contents[org.id] ?? TicketsScreenContent(org)
    }

    /// Whether the viewer has the tasks of `org`, as the owner's read of it says: the tab of a unit needs it. A read still going, or a first one that failed, is not an answer: the tab
    /// is kept (`.loading`, `.unknown`). Once a read has finished, an org that is not among the ones read is one the owner may not read (403, 404, or a node with no capability
    /// `tickets`), and the tab is not offered. An org that was read has its tab, and one whose read failed says so in the tab's frame.
    public func access(of org: String) -> TabAccess {
        if let read = orgs.first(where: { $0.id == org }) { return read.answer == nil ? .unknown : .available }
        if hasRead { return .none }
        if failureReason != nil { return .unknown }
        return .loading
    }

    // MARK: Reading

    public func refresh() async {
        isReading = true
        defer { isReading = false }
        do {
            let (source, retry) = (source, retry)
            let me = try await source.me()
            needsSignIn = false
            let about = try await retry.run { try await source.about() }
            listsPrioritize = about.capabilities.contains("prioritize")
            canPrioritize = about.capabilities.contains("prioritize") && signer != nil && outbox != nil
            canCreate = about.capabilities.contains("createTicket") && signer != nil && outbox != nil
            guard about.capabilities.contains("tickets") else {
                setOrgs([])
                isAvailable = false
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
            apply(zip(me.orgs, results).map { ($0, $1) })
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
            read = failed(Ja.Desk.signInEnded)
        } catch is CancellationError {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            read = failed(DeskStore.reason(error))
        }
    }

    /// The orgs after a read that failed: the orgs that were read stay, with the reason, and a read that never worked is unreadable.
    private func failed(_ reason: String) -> Reading<[OrgTickets], String> {
        read.whole.map { .complete($0, refreshFailed: reason) } ?? .unreadable(failures: [ReadFailure(why: reason)])
    }

    private enum OrgRead: Sendable {
        case answer(OrgTicketsAnswer)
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
            return .answer(answer)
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

    /// Takes what was read, org by org in the account's order. An org that failed keeps what was read of it before, said with when; one never
    /// read says why; one that refused is left out. A read in which no org was read now says the failure, and a failed first read has not
    /// answered.
    private func apply(_ results: [(OrgRef, OrgRead)]) {
        let stamp = now()
        var next: [OrgTickets] = []
        var failure: String?
        var isReadNow = false
        for (org, result) in results {
            switch result {
            case .answer(let answer):
                next.append(OrgTickets(id: org.id, label: org.label, answer: answer, readAt: stamp))
                isReadNow = true
            case .refused:
                break
            case .failed(let reason):
                failure = failure ?? reason
                let earlier = orgs.first { $0.id == org.id && $0.answer != nil }
                next.append(OrgTickets(id: org.id, label: org.label, answer: earlier?.answer, readAt: earlier?.readAt, failure: reason))
            case .signInEnded:
                needsSignIn = true
                read = failed(Ja.Desk.signInEnded)
                return
            case .cancelled:
                return
            }
        }
        if !hasRead, !isReadNow, let failure {
            read = failed(failure)
            return
        }
        setOrgs(next, refreshFailed: isReadNow ? nil : failure)
        isAvailable = next.contains { $0.answer != nil }
    }

    // MARK: Asking for a new task

    /// Asks for a new task: signs the request (Face ID), keeps the signed decision on the device, and is done; the node is told from the outbox, as often as it takes, and the screen reads
    /// again once it has. A request is kept once for each envelope: two tasks of one title are two tasks.
    public func createTicket(title: String, priority: TicketPriority?, at place: NewTask.Place, org: String, team: String) async -> NewTask.Outcome {
        guard canCreate, let signer, let outbox else { return .failed(Ja.NewTask.notSent) }
        let decision = PreparedDecision(newTicketAt: place.target, title: title, priority: priority, org: org, team: team)
        do {
            let signed = try await signer.sign(decision)
            let itemID = PendingDecision.newTicketItemID(org: org, team: team, id: signed.envelope.id)
            try outbox.keep(PendingDecision(itemID: itemID, signed: signed, isComment: false, createdAt: now()))
            Task {
                await outbox.flush()
                await refresh()
            }
            return .kept
        } catch let error as CannotSignError {
            return .failed(error.message)
        } catch NodeError.sessionExpired {
            needsSignIn = true
            return .failed(Ja.Outbox.signInEndedUnsent)
        } catch OutboxError.notKept {
            return .failed(Ja.Outbox.notKept)
        } catch let failure as SigningFailure {
            // A cancelled confirmation is no failure and says nothing; a lock says what to do.
            return failure.words.map(NewTask.Outcome.failed) ?? .cancelled
        } catch {
            return .failed(Ja.NewTask.notSent)
        }
    }

    // MARK: Setting a priority

    /// Whether decisions can be kept here at all: a store with no outbox only reads.
    var hasDecisionOutbox: Bool { outbox != nil }

    /// The decision kept on the device for a ticket's priority, if one is: there is one at most for each.
    func keptDecision(org: String, team: String, target: String) -> PendingDecision? {
        let itemID = PendingDecision.priorityItemID(org: org, team: team, target: target)
        return outbox?.entries.first { $0.itemID == itemID }
    }

    /// Whether the outbox is sending the entry now.
    func isSending(_ entry: PendingDecision) -> Bool { outbox?.sending.contains(entry.id) == true }

    /// Sets a ticket's priority: signs the pick (Face ID), keeps the signed decision on the device, and is done; the node is told from the
    /// outbox, as often as it takes, and the screen reads again once it has. The ticket shows the new value only when the node's answer says
    /// it: that read can come before the team's node has applied the pick (a team on another node answers it later), and then the next read
    /// shows it. Only a ticket that has `prioritizeWith` can be picked for, and only one pick of a ticket is kept at a time.
    public func setPriority(_ choice: PriorityChoice, of ticket: TicketLine) async {
        guard canPrioritize, let signer, let outbox, let target = ticket.prioritizeWith, !settingPriority.contains(ticket.id) else { return }
        settingPriority.insert(ticket.id)
        priorityFailure = nil
        priorityFailureTicket = ticket.id
        defer { settingPriority.remove(ticket.id) }
        let decision = PreparedDecision(priority: choice, target: target, org: ticket.org, team: ticket.team, title: ticket.title)
        do {
            let signed = try await signer.sign(decision)
            let itemID = PendingDecision.priorityItemID(org: ticket.org, team: ticket.team, target: target)
            try outbox.keep(PendingDecision(itemID: itemID, signed: signed, isComment: false, createdAt: now()))
            // Sent from the outbox, which the owner is not waiting for; what the node took is read again.
            Task {
                await outbox.flush()
                await refresh()
            }
        } catch let error as CannotSignError {
            priorityFailure = error.message
        } catch NodeError.sessionExpired {
            needsSignIn = true
            priorityFailure = Ja.Outbox.signInEndedUnsent
        } catch OutboxError.notKept {
            priorityFailure = Ja.Outbox.notKept
        } catch OutboxError.alreadyDecided {
            priorityFailure = Ja.Tickets.alreadyKept
        } catch let failure as SigningFailure {
            // A cancelled confirmation is no failure and says nothing; a lock says what to do.
            priorityFailure = failure.words
        } catch {
            priorityFailure = Ja.Tickets.notSent
        }
    }
}
