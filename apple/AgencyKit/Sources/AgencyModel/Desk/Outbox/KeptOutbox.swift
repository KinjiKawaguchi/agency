import AgencyAPI
import Foundation
import Observation

/// What the outbox needs of something it keeps until the node has taken it: a decision, or any other signed document that is sent again and
/// again, always the same bytes with the same id.
public protocol KeptItem: Equatable, Identifiable, Sendable where ID == String {
    /// What it keeps off the desk while it is kept (`DeskItem.id` for a decision).
    var itemID: String { get }
    var attempts: Int { get }
    /// Whether it takes the desk item off the pile while it is kept: a decision does, a comment on a request that stays open does not.
    var isDecision: Bool { get }
    /// The request it is one of the answers to: a later one waits for it, so that the node gets them in the order they were written. `nil` for what keeps no such order.
    var answeredID: String? { get }
    /// Whether it waits for the owner to act on a refusal that sending again will not change.
    var isFinallyRefused: Bool { get }
    /// Not before: after a failure that sending again may mend. `nil` is now.
    var nextAttemptAt: Date? { get }
    func isDue(at now: Date) -> Bool
    /// A try that did not take: one more attempt, why, and when to try again (`nil` for a refusal that is final).
    mutating func recordFailure(reason: String, isFinal: Bool, retryAt: Date?)
    /// The same, with the HTTP status the node refused with when it answered: an item may say a refusal in words chosen by it. An item that
    /// does not need it keeps the form above.
    mutating func recordFailure(reason: String, isFinal: Bool, status: Int?, retryAt: Date?)
    /// "Send again": whatever stopped it is forgotten, and it is due now.
    mutating func readyToSendAgain()
    /// Whether it was signed longer ago than the protocol lets the node take it, so that sending it would only be refused. What has no such age (a message has its own) is never.
    func isPastMaxAge(at now: Date) -> Bool
    /// It stops for its age: failed for good, with nothing to wait for and no reason, since no node refused it.
    mutating func stopForAge()
    /// Whether it has been tried for as long as it is tried: what has no such time (a decision has its age) is never.
    func isTriedOut(at now: Date) -> Bool
    /// It stops being tried for want of reaching the node in that time: failed for good, with the way to send it again or to discard it.
    mutating func stopUnreachable()
}

extension KeptItem {
    public var isDecision: Bool { true }
    public var answeredID: String? { nil }
    public func isPastMaxAge(at now: Date) -> Bool { false }
    public mutating func stopForAge() {}
    public func isTriedOut(at now: Date) -> Bool { false }
    public mutating func stopUnreachable() {}

    public mutating func recordFailure(reason: String, isFinal: Bool, status: Int?, retryAt: Date?) {
        recordFailure(reason: reason, isFinal: isFinal, retryAt: retryAt)
    }
}

/// Where the kept items live between launches. A write that fails throws: an item that cannot be kept is not accepted.
public struct KeptStore<Item: Sendable>: Sendable {
    /// What is kept. An empty list means nothing is: a file that exists and cannot be read now throws, and is not taken for an empty one.
    public let load: @Sendable () throws -> [Item]
    public let save: @Sendable ([Item]) throws -> Void

    public init(load: @escaping @Sendable () throws -> [Item], save: @escaping @Sendable ([Item]) throws -> Void) {
        self.load = load
        self.save = save
    }
}

/// What the owner has signed and the node has not yet taken (agency#447). An item is written here, signed, before the desk moves on; it
/// leaves only when the node has taken it (any 2xx), or when the owner discards a failed one. Sending is the same document each time, so a
/// lost answer and a resend never make two. What an item is and how it is sent is the caller's: this keeps, retries, and lets go.
@MainActor
@Observable
open class KeptOutbox<Item: KeptItem> {
    public private(set) var entries: [Item]
    /// The entries being sent now.
    public private(set) var sending: Set<String> = []
    /// The Access sign-in has ended: nothing is sent until `signInRan()`, and nothing is dropped.
    public private(set) var needsSignIn = false
    /// The kept items can be read. When they cannot (the file is protected until the first unlock, or a read failed), nothing new is kept:
    /// writing the file then would replace what is in it.
    public private(set) var isReadable: Bool
    /// The items whose document the node took in the flush going on: they stay off the pile until the desk has been read again, so that a
    /// taken request does not come back for the length of a round trip.
    public private(set) var justTaken: Set<String> = []
    /// The items the node took, for an outbox that keeps them (`keepsTaken`): each stays here, as it was when sent, until the caller says its document is shown
    /// from where the node holds it (`settle`). Nothing here is written to the store: the node has them.
    public private(set) var takenItems: [Item] = []

    @ObservationIgnored private let store: KeptStore<Item>
    @ObservationIgnored private let keepsTaken: Bool
    @ObservationIgnored private let submit: @Sendable (Item) async throws -> Void
    @ObservationIgnored private let now: @Sendable () -> Date
    @ObservationIgnored private var isFlushing = false
    /// Set by a flush asked for while one goes on, so that the one going on makes another pass; the callers wait in `waiting`.
    @ObservationIgnored private var runsAgain = false
    @ObservationIgnored private var waiting: [CheckedContinuation<Void, Never>] = []
    /// Runs once after a flush in which the node took something: the desk is read again.
    @ObservationIgnored public var didTake: (@MainActor () async -> Void)?

    /// - Parameter keepsTaken: an item the node took is kept in `takenItems` until `settle`, so that what shows it does not lose it for the time the node's own copy takes to be read.
    public init(store: KeptStore<Item>, submit: @escaping @Sendable (Item) async throws -> Void, keepsTaken: Bool = false, now: @escaping @Sendable () -> Date = { Date() }) {
        self.store = store
        self.submit = submit
        self.keepsTaken = keepsTaken
        self.now = now
        let stored = try? store.load()
        entries = stored.map { $0 } ?? []
        isReadable = stored != nil
    }

    /// The desk items that have something kept: they do not come back on the pile, and the counts leave them.
    public var decidedItemIDs: Set<String> { Set(entries.filter(\.isDecision).map(\.itemID)).union(justTaken) }

    /// Whether something signed is kept and waiting to be sent: something for a send to do.
    public var hasSignedEntries: Bool { !entries.isEmpty }

    /// The entries that wait for the owner to decide what to do with them.
    public var failed: [Item] { entries.filter(\.isFinallyRefused) }

    /// When a flush is worth running again: now for what is due, or when the next retry is due. `nil` when nothing waits, or when the owner
    /// has to act first (the sign-in ended, or the items stopped for good).
    public var retryAt: Date? {
        guard !needsSignIn else { return nil }
        return unheld.filter { !$0.isFinallyRefused }.map { $0.nextAttemptAt ?? now() }.min()
    }

    /// When the next entry that waits for a retry is due, if any: the app wakes a flush then.
    public var nextDue: Date? {
        unheld.filter { !$0.isFinallyRefused }.compactMap(\.nextAttemptAt).min()
    }

    /// Whether it waits for an answer kept before it on the same request (spec/answer-order). One refused for good holds nothing: it is not sent again as it is.
    private func isHeld(_ entry: Item) -> Bool {
        guard let request = entry.answeredID else { return false }
        return entries.prefix { $0.id != entry.id }.contains { $0.answeredID == request && !$0.isFinallyRefused }
    }

    /// The entries that wait for nothing kept before them: the only ones that are sent, or that a later run is asked for.
    private var unheld: [Item] { entries.filter { !isHeld($0) } }

    // MARK: Keeping

    /// Keeps a signed item: written before anything else happens, and refused when it cannot be written.
    public func keep(_ item: Item) throws {
        if !isReadable { reload() }
        guard isReadable else { throw OutboxError.notKept }
        guard !entries.contains(where: { $0.itemID == item.itemID && $0.isDecision }) else { throw OutboxError.alreadyDecided }
        let next = entries + [item]
        do { try store.save(next) } catch { throw OutboxError.notKept }
        entries = next
    }

    /// The owner lets go of an item that the node refused for good: the desk item can be decided again. One that is still waiting to be
    /// sent or tried again, or is being sent, is not let go of: the node may take it any moment.
    @discardableResult
    public func discard(_ id: String) -> Bool {
        guard !sending.contains(id), let entry = entries.first(where: { $0.id == id }), entry.isFinallyRefused else { return false }
        let next = entries.filter { $0.id != id }
        guard (try? store.save(next)) != nil else { return false }
        entries = next
        return true
    }

    /// Reads the kept items again: another run of the app (a wake that sent some while this one was suspended) may have changed them,
    /// and a file that could not be read may be readable now. Not while a flush is going on, which has its own view of them.
    public func reload() {
        guard !isFlushing else { return }
        guard let stored = try? store.load() else {
            isReadable = false
            return
        }
        entries = stored
        isReadable = true
    }

    // MARK: Sending

    /// "Send again": the same document, now.
    public func sendAgain(_ id: String) async {
        guard !sending.contains(id), let index = entries.firstIndex(where: { $0.id == id }) else { return }
        entries[index].readyToSendAgain()
        persist()
        await flush()
    }

    /// The Access sign-in ran: what waited for it goes now.
    public func signInRan() async {
        needsSignIn = false
        await flush()
    }

    /// Sends every entry that is due and not held behind another. One flush at a time: a call while one goes on waits for it, and what was kept or became due
    /// meanwhile is sent in another pass before it returns. An ended sign-in stops it and the entries stay.
    public func flush() async {
        if isFlushing {
            runsAgain = true
            await withCheckedContinuation { waiting.append($0) }
            return
        }
        isFlushing = true
        var taken: Set<String> = []
        repeat {
            runsAgain = false
            taken.formUnion(await pass())
        } while runsAgain
        isFlushing = false
        if !taken.isEmpty {
            await didTake?()
            // Only what this flush took: another flush that started meanwhile has its own items to let go of when its desk is read.
            justTaken.subtract(taken)
        }
        let joined = waiting
        waiting = []
        for continuation in joined { continuation.resume() }
    }

    /// One try of every entry that is due, in the order kept, so that one held behind an earlier one goes in the same pass once that one is done with; the items
    /// the node took.
    private func pass() async -> Set<String> {
        var taken: Set<String> = []
        for id in entries.map(\.id) {
            guard !needsSignIn, let entry = entries.first(where: { $0.id == id }), entry.isDue(at: now()), !isHeld(entry) else { continue }
            if await send(entry) { taken.insert(entry.itemID) }
        }
        return taken
    }

    /// Whether the node took it. An item signed longer ago than the protocol allows is not sent: it stops, and the owner discards it and decides again.
    private func send(_ entry: Item) async -> Bool {
        if entry.isPastMaxAge(at: now()) {
            stop(entry.id)
            return false
        }
        sending.insert(entry.id)
        defer { sending.remove(entry.id) }
        do {
            try await submit(entry)
            took(entry.id)
            return true
        } catch {
            // Cut short (the app left the screen, or the system's time ran out): the node has said nothing, so no failed try is counted,
            // and the entry is due again at once.
            guard !Task.isCancelled else { return false }
            switch SendFailure.of(error) {
            case .taken:
                took(entry.id)
                return true
            case .signInEnded: needsSignIn = true
            case .retry(let reason, let asked): failed(entry.id, reason: reason, isFinal: false, status: nil, asked: asked)
            case .final(let reason): failed(entry.id, reason: reason, isFinal: true, status: Self.status(of: error), asked: nil)
            }
            return false
        }
    }

    private func stop(_ id: String) {
        guard let index = entries.firstIndex(where: { $0.id == id }) else { return }
        entries[index].stopForAge()
        persist()
    }

    private func took(_ id: String) {
        if let entry = entries.first(where: { $0.id == id }) {
            if entry.isDecision { justTaken.insert(entry.itemID) }
            if keepsTaken {
                // What it went through to be taken is no part of how it stands now: it was sent.
                var sent = entry
                sent.readyToSendAgain()
                takenItems.removeAll { $0.id == id }
                takenItems.append(sent)
            }
        }
        entries.removeAll { $0.id == id }
        persist()
    }

    /// The caller shows these items from where the node holds them: they are let go of here.
    public func settle(_ ids: Set<String>) {
        guard takenItems.contains(where: { ids.contains($0.id) }) else { return }
        takenItems.removeAll { ids.contains($0.id) }
    }

    /// The HTTP status the node answered with, when it answered.
    private static func status(of error: Error) -> Int? {
        if case NodeError.http(let status, _) = error { return status }
        return nil
    }

    private func failed(_ id: String, reason: String, isFinal: Bool, status: Int?, asked: TimeInterval?) {
        guard let index = entries.firstIndex(where: { $0.id == id }) else { return }
        let wait = SendFailure.wait(afterAttempts: entries[index].attempts + 1, asked: asked)
        entries[index].recordFailure(reason: reason, isFinal: isFinal, status: status, retryAt: now().addingTimeInterval(wait))
        // A try that would be made again, but the time it is tried for is up: it stops, and says the node was not reached.
        if !isFinal, entries[index].isTriedOut(at: now()) { entries[index].stopUnreachable() }
        persist()
    }

    /// A write that fails here loses nothing that was kept: the entries are in memory and were written before; the next change writes again.
    private func persist() {
        try? store.save(entries)
    }
}
