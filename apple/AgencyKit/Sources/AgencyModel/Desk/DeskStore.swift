import AgencyAPI
import AgencyProtocol
import Foundation
import Observation

/// Where the desk reads from: the home node's Client API. `NodeClient` is the real one.
public protocol DeskSource: TeamSnapshotSource {
    func decisions(limit: Int) async throws -> DecisionLog
    func decision(id: String) async throws -> DecisionEntry
}

extension NodeClient: DeskSource {}

/// Signs a prepared decision with this device's key. The app's implementation asks for Face ID; tests use a stand-in. Sending is the
/// outbox's: a signed decision is kept and sent from there, as often as it takes.
public protocol DeskSigner: Sendable {
    func sign(_ decision: PreparedDecision) async throws -> SignedDecision
}

/// Where unsent drafts are kept between launches.
public protocol DraftStorage: Sendable {
    func load() -> [String: DeskDraft]
    func save(_ drafts: [String: DeskDraft])
}

/// The desk: the pile, the owner's drafts, and what happens when one is sent.
@MainActor
@Observable
public final class DeskStore {
    /// How the last read that ended came out, for what has to act on a read ending (the push registration, the sign-in asked for, a notification's request looked for).
    /// It is `nil` while a read is under way and before the first one has ended; it says nothing of whether what was read is whole (that is `read`).
    public enum ReadEnd: Equatable, Sendable {
        case loaded
        case failed(String)
    }

    /// What the node's views hold, before the decisions the owner has made and the node has not yet taken are taken off.
    private var openItems: [DeskItem] = []
    /// The pile: what waits for the owner. A decision that is kept and not yet taken is not in it, and does not come back while its
    /// entry exists (pending, sending or refused), though the node's own view still shows the request.
    public var items: [DeskItem] {
        let decided = decidedItemIDs
        return openItems.filter { !decided.contains($0.id) }
    }

    /// The items the owner has decided that are not settled yet: kept on this device and not yet taken, or taken by the node and still `queued` in
    /// its decision log (the node's own view lists the request until the team has applied it, and it must not come back meanwhile).
    public var decidedItemIDs: Set<String> {
        outbox.decidedItemIDs.union(QueuedDecisions.itemIDs(in: recent, among: teams))
    }
    public private(set) var teams: [Team] = []
    public private(set) var recent: [DecisionEntry] = []
    /// The recoveries the node says wait, one for each org: shown above the desk until the node stops saying it. What was
    /// said last stays when a later read fails.
    public private(set) var recoveries: [RecoveryNotice] = []
    /// What waits for the root key's owner to sign, once the node has said; `nil` when nothing waits or before it answered.
    public var rootChanges: RootChangeNotice? {
        held.flatMap { RootChangeNotice(me: $0.me, names: $0.names, listsHeldApprovals: listsHeldApprovals) }
    }
    /// The account and the names `rootChanges` is made of, as last read.
    private var held: (me: Me, names: HeldChangeNames)?
    /// Whether the home node lists the capability `heldApprovals`, which may be said before or after the account is read.
    private var listsHeldApprovals = false
    /// What the node says the viewer is (a member it hosts, or anyone else), once it has said: it decides which screens are offered. A
    /// store made for the same node and account as one that had been told (after a key reset) starts from what that one knew, until the
    /// node says it again; otherwise it starts as `loading`.
    public private(set) var standing: Standing = .loading
    /// The name the home node gives the account, once it has said.
    public private(set) var accountLabel: String?
    public private(set) var recentFailure: String?
    /// What the desk has read of the account's teams, by `org/team`: `loading` until a team has answered, `partial` while some have not (still being read, or unreadable),
    /// `complete` once every team has an answer (a team whose later read failed keeps its last one, and the reading says so with `refreshFailed`), `unreadable` when the
    /// account could not be read at all. A count or an empty line is drawn only from a complete one.
    public private(set) var read: Reading<[Team], String> = .loading
    public private(set) var readEnd: ReadEnd?
    /// Whether a read is under way now.
    public private(set) var isReading = false
    /// Teams whose view could not be read, by `org/team`, with the reason.
    public private(set) var teamFailures: [String: String] = [:]
    /// The Access session ended: the sign-in has to run again before anything else works.
    public private(set) var needsSignIn = false
    /// The sign-in that is needed is the first one: there was no token to end. The screen asks for it in its own words and not as one that expired.
    public private(set) var isFirstSignIn = false
    public private(set) var drafts: [String: DeskDraft]
    /// The items being signed now (the owner is confirming with Face ID).
    public private(set) var sending: Set<String> = []
    /// Why the last attempt to decide an item failed (it could not be signed or kept). The draft is kept.
    public private(set) var sendFailures: [String: String] = [:]

    /// Whether the home node lists the capability `richRequests`: an explanation is drawn only from such a node, and a request is drawn from its `context`,
    /// which says the same as plain text, otherwise (and until the node has said what it has).
    public private(set) var listsRichRequests = false

    /// What the node said of itself (`nil` while it has not): sets whether the explanations it serves are drawn, and whether a held change may be approved from here.
    public func nodeSaid(_ about: About?) {
        listsRichRequests = about?.has(.richRequests) ?? false
        listsHeldApprovals = about?.has(.heldApprovals) ?? false
    }

    /// The explanation of a request as far as the node lists the capability for it: none from a node that does not.
    public func explanation(of item: DeskItem) -> Explanation? { listsRichRequests ? item.request.explanation : nil }

    /// Which replies of the requests the owner has seen: the inbox marks a request that has a new one.
    public let seen: InboxSeen
    /// Whether the owner is asked to confirm before a decision is signed and sent (a setting of this device).
    public let confirmation: DecisionConfirmation
    @ObservationIgnored let source: any DeskSource
    /// Where the names a held change refers to are read from; none reads nothing, and a change is then said with ids.
    @ObservationIgnored private let heldNames: (any HeldChangeNamesSource)?
    @ObservationIgnored private let signer: any DeskSigner
    /// The decisions kept on this device until the node has taken them.
    public let outbox: DecisionOutbox
    @ObservationIgnored private let storage: any DraftStorage
    @ObservationIgnored private let afterSend: @Sendable () async -> Void
    @ObservationIgnored private let retry: RetryPolicy
    /// The last view read of each team, kept when a later read of it fails.
    @ObservationIgnored private var lastRead: [String: Team] = [:]

    /// - Parameter afterSend: runs after a decision was sent and before the desk is read again, to drop
    ///   what a shared cache holds from before it.
    /// - Parameter retry: how a team whose view is not ready is asked again, while the others are shown.
    /// - Parameter heldNames: reads the names a held change refers to (a unit, a team, a KPI) and the present target and budget, so that the change is said by its names.
    public init(
        source: any DeskSource, signer: any DeskSigner, outbox: DecisionOutbox, storage: any DraftStorage,
        afterSend: @escaping @Sendable () async -> Void = {}, retry: RetryPolicy = .standard, standing: Standing = .loading,
        seen: InboxSeen = InboxSeen(), confirmation: DecisionConfirmation = DecisionConfirmation(), heldNames: (any HeldChangeNamesSource)? = nil
    ) {
        self.heldNames = heldNames
        self.seen = seen
        self.confirmation = confirmation
        self.standing = standing
        self.source = source
        self.signer = signer
        self.outbox = outbox
        self.storage = storage
        self.afterSend = afterSend
        self.retry = retry
        drafts = storage.load()
        // A decision the node took is read again, so that the pile and the counts follow the node's own view.
        outbox.didTake = { [weak self] in
            await afterSend()
            await self?.refresh()
        }
    }

    /// A sign-in succeeded. It may be as another account of the node, so the name read before may not be this one's: the next read says it.
    public func signedIn() { accountLabel = nil }

    /// Whether the last read that finished failed, wholly (the account, the sign-in) or in part (a team that could not be
    /// read, so the number is not the whole desk). Set when a read fails and cleared when one finishes without a
    /// failure; a read under way leaves it as it was, so a place that shows the number (the Mac's menu bar) does not
    /// look current while the next read of a node that is down is still waiting.
    public private(set) var isReadFailing = false

    /// Whether the node has answered: a read finished, or a team's view was read. Before that the lists are empty because
    /// nothing was read, not because nothing is there, and a screen shows that it is loading, not an empty desk.
    public var hasAnswer: Bool {
        switch read {
        case .complete, .partial: true
        case .loading, .unreadable: false
        }
    }

    /// Whether every team of the account has an answer or a failure, so that nothing is still waiting to be read.
    var isSettled: Bool {
        switch read {
        case .complete: true
        case .partial(_, let missing): !missing.contains { $0.state == .loading }
        case .loading, .unreadable: false
        }
    }

    /// The number for the tab and the app icon. `0` also before the node has answered: use `knownWaitingCount` where
    /// "not read yet" must not look like "nothing waits".
    public var waitingCount: Int { Desk.waitingCount(teams, excluding: decidedItemIDs) }

    /// How many requests wait for the owner, or `nil` until every team has been asked (then it stays known: a refresh under way
    /// or a failed one keeps the last number). When a team could not be read the number is of the others: it is said while it is above nothing, and is never 0 then, since a team
    /// that could not be read may hold what waits.
    public var knownWaitingCount: Int? {
        switch read {
        case .complete: waitingCount
        case .partial: isSettled && waitingCount > 0 ? waitingCount : nil
        case .loading, .unreadable: nil
        }
    }
    public var situation: Situation { Situation(teams: teams, items: items) }

    public func item(_ id: String) -> DeskItem? { items.first { $0.id == id } }

    /// Whether the read that was last asked for has ended, with the teams' answers or without them. While it has not, a team that has not answered may still hold what is not
    /// among `items` yet.
    public var hasReadEnded: Bool { readEnd != nil }

    /// The changes that wait for the root key's owner, as cards of the inbox. None when the node says none wait; the inbox is drawn only once the
    /// node has answered, so an empty list here is the node's word.
    public var signatures: [RootChangeNotice.Item] { rootChanges?.items ?? [] }

    // MARK: Reading

    /// The names the held changes refer to, read for the orgs that hold a change that needs them; none when no source was given.
    private func heldChangeNames(for me: Me) async -> HeldChangeNames {
        guard let heldNames else { return .none }
        return await HeldChangeNames.read(for: me, from: heldNames)
    }

    /// Reads every team's view and the recent decisions. A team that cannot be read does not hide the others.
    public func refresh() async {
        let before = readEnd
        readEnd = nil
        isReading = true
        defer { isReading = false }
        do {
            let me = try await source.me()
            // Before anything else is awaited, so that a sign-in made meanwhile is not followed by the name read before it.
            accountLabel = me.account.label
            recoveries = RecoveryNotice.all(in: me.orgs)
            held = (me: me, names: await heldChangeNames(for: me))
            standing = Standing(me: me)
            let keys = Set(me.orgs.flatMap { org in org.teams.map { "\(org.id)/\($0.id)" } })
            var snapshots: [(key: String, result: Result<TeamSnapshot, Error>)] = []
            // Each team is shown as soon as it answers, so one that is not ready does not hold back the others.
            await TeamReader.read(me.orgs, readBy: me.account.id, from: source, retry: retry) { key, result in
                snapshots.append((key: key, result: result))
                apply(snapshots, keys: keys)
            }
            apply(snapshots, keys: keys)
            await refreshRecent()
            needsSignIn = false
            isFirstSignIn = false
            isReadFailing = !teamFailures.isEmpty
            readEnd = .loaded
        } catch where Self.isCancelled(error) {
            // The screen that asked went away (the Mac's sidebar cancels the desk's read when another screen is chosen):
            // that says nothing about the node, so what was known stays as it was.
            readEnd = before
        } catch NodeError.sessionExpired {
            needsSignIn = true
            isFirstSignIn = false
            fail(Ja.Desk.signInEnded)
        } catch NodeError.notSignedIn {
            needsSignIn = true
            isFirstSignIn = true
            fail(Ja.Failure.notSignedIn)
        } catch {
            // Nothing earlier to go by: the viewer is taken for anyone else, whose screens show their own failures. A sign-in that has
            // ended (above) says nothing of who is asking, so it leaves the viewer not yet told.
            if standing == .loading { standing = .unknown }
            fail(Self.reason(error))
        }
    }

    /// A read that failed as a whole: what was read stays, with the reason, and an account never read is unreadable.
    private func fail(_ reason: String) {
        isReadFailing = true
        readEnd = .failed(reason)
        switch read {
        case .loading, .unreadable: read = .unreadable(failures: [ReadFailure(why: reason)])
        case .complete(let teams, _): read = .complete(teams, refreshFailed: reason)
        case .partial: break
        }
    }

    /// A read the screen that asked for it went away from (the Mac's sidebar cancels it when another screen is chosen): it says
    /// nothing about the node.
    static func isCancelled(_ error: Error) -> Bool {
        error is CancellationError || (error as? URLError)?.code == .cancelled
    }

    /// A team that was read keeps its last answer when a later read of it fails, as the web client does, and
    /// its failure is still reported; a team the account no longer lists is dropped.
    private func apply(_ snapshots: [(key: String, result: Result<TeamSnapshot, Error>)], keys: Set<String>) {
        let arrived = Set(snapshots.map(\.key))
        // A team that has not answered in this read yet keeps what was said of it before, its failure included.
        var failures = teamFailures.filter { keys.contains($0.key) && !arrived.contains($0.key) }
        var answers = lastRead.filter { keys.contains($0.key) }
        for (key, result) in snapshots {
            switch result {
            case .success(let snapshot): answers[key] = Team(snapshot: snapshot)
            case .failure(let error): failures[key] = Self.reason(error)
            }
        }
        lastRead = answers
        let loaded = keys.sorted().compactMap { answers[$0] }
        teams = loaded
        teamFailures = failures
        settle(keys: keys, answers: answers, failures: failures)
        openItems = Desk.openItems(loaded)
        // What the owner saw of a request is forgotten only when every team of the account has answered in this read: a team that has not answered yet
        // (the teams are shown as they answer) may still hold the requests it is kept for.
        let answered = Set(snapshots.compactMap { entry in if case .success = entry.result { entry.key } else { nil } })
        seen.observe(openItems, isComplete: answered == keys)
    }

    /// What the desk has read, from what each team has said: whole when every team has an answer, partial while one has none, and nothing yet while none has answered
    /// (a refresh in which nothing has answered yet leaves what was read before).
    private func settle(keys: Set<String>, answers: [String: Team], failures: [String: String]) {
        let ordered = keys.sorted()
        let loaded = ordered.compactMap { answers[$0] }
        let missing = ordered.filter { answers[$0] == nil }.map { key in
            failures[key].map { Missing(part: key, state: .unreadable, why: $0) } ?? Missing(part: key, state: .loading)
        }
        if missing.isEmpty {
            let failed = ordered.compactMap { failures[$0] }.first
            read = .complete(loaded, refreshFailed: failed)
        } else if loaded.isEmpty, missing.contains(where: { $0.state == .loading }) {
            if case .unreadable = read { read = .loading }
        } else {
            read = .partial(readSoFar: loaded, missing: missing)
        }
    }

    private func refreshRecent() async {
        do {
            recent = try await source.decisions(limit: 20).entries
            recentFailure = nil
        } catch {
            recentFailure = Self.reason(error)
        }
    }

    // MARK: Drafts

    public func draft(for id: String) -> DeskDraft { drafts[id] ?? DeskDraft() }

    public func setText(_ text: String, for id: String) {
        update(id) { $0.text = text }
    }

    /// Sets the place of the request's page the words are about, or none for the whole request.
    public func setPlace(_ place: PagePlace?, for id: String) {
        update(id) { $0.place = place }
    }

    /// Picks an option, or lets go of it when it is picked again.
    public func toggleOption(_ key: String, for id: String) {
        update(id) { $0.optionKey = $0.optionKey == key ? nil : key }
    }

    private func update(_ id: String, _ change: (inout DeskDraft) -> Void) {
        var draft = drafts[id] ?? DeskDraft()
        change(&draft)
        drafts[id] = draft.isEmpty ? nil : draft
        sendFailures[id] = nil
        storage.save(drafts)
    }

    // MARK: Sending

    /// The comments the owner wrote on a request that the node has not taken yet, oldest first: the thread shows them as their own posts.
    public func pendingComments(for id: String) -> [PendingDecision] {
        outbox.entries.filter { $0.itemID == id && $0.isComment }
    }

    /// Decides: signs the reply (Face ID), keeps the signed envelope on the device, and is done. A decision takes the item off the pile at once; a comment leaves it open. The node
    /// is told from the outbox, as often as it takes, and the owner does not wait for it. The draft is kept when the reply cannot be
    /// signed or kept. Nothing is decided twice for one item.
    public func send(_ reply: DeskReply, for id: String) async {
        guard let item = item(id), !sending.contains(id) else { return }
        let decision: PreparedDecision
        do { decision = try item.prepare(reply) } catch {
            sendFailures[id] = Self.reason(error)
            return
        }
        sending.insert(id)
        sendFailures[id] = nil
        defer { sending.remove(id) }
        do {
            let signed = try await signer.sign(decision)
            try outbox.keep(PendingDecision(itemID: id, signed: signed, isComment: decision.isComment, createdAt: Date()))
            drafts[id] = nil
            storage.save(drafts)
            // Sent from the outbox, which the owner is not waiting for.
            Task { await outbox.flush() }
        } catch NodeError.sessionExpired {
            needsSignIn = true
            isFirstSignIn = false
            sendFailures[id] = Ja.Outbox.signInEndedUnsent
        } catch OutboxError.notKept {
            sendFailures[id] = Ja.Outbox.notKept
        } catch where SigningFailure.isCancelled(error) {
            // A cancelled confirmation is no failure: the draft stays and nothing is said.
        } catch {
            sendFailures[id] = Self.reason(error)
        }
    }

    /// The owner lets go of a decision the node refused for good: the item returns to the pile with what they typed and picked.
    public func discardDecision(_ id: String) {
        guard let entry = outbox.entries.first(where: { $0.id == id }), outbox.discard(id) else { return }
        // A priority and a new task are no request of the pile: there is nothing to give back.
        guard !entry.isPriority, !entry.isNewTicket else { return }
        // The text was signed with the line of its place first: the draft is given back as the words and their place.
        let placed = PagePlaces.placed(entry.text)
        drafts[entry.itemID] = DeskDraft(text: placed.body, optionKey: entry.choice, place: placed.place).keeping(draft(for: entry.itemID))
        storage.save(drafts)
    }

    // MARK: Errors

    static func reason(_ error: Error) -> String {
        switch error {
        case NodeError.http(_, let message?) where message == NodeClient.noSuchConversationMessage: Ja.Failure.noSuchConversation
        case NodeError.http(_, let message?): message
        case NodeError.http(let status, nil): "HTTP \(status)"
        case NodeError.busy(_, let message?, _): message
        case NodeError.busy(let status, nil, _): "HTTP \(status)"
        case NodeError.notSignedIn: Ja.Failure.notSignedIn
        case NodeError.sessionExpired: Ja.Desk.signInEnded
        case NodeError.unreadable: Ja.Failure.unreadable
        case EnvelopeError.unknownKind: Ja.Paper.cannotAnswerHere
        case let error as DeskReplyError: Ja.Failure.reply(error)
        case let failure as SigningFailure: failure.words ?? ""
        default: error.localizedDescription
        }
    }
}
