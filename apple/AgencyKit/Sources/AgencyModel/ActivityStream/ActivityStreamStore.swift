import AgencyAPI
import Foundation
import Observation

/// Where the stream reads from: the home node's Client API. `NodeClient` is the real one. A read must give up when its task is cancelled.
public protocol ActivitySource: Sendable {
    func activity(org: String, team: String, since: Date, limit: Int?) async throws -> Activity
}

extension NodeClient: ActivitySource {}

/// What moved in the teams of the account, kept up to date by rounds: each round reads every team on its own (one that is slow to answer holds back no other), from a second before the last
/// event seen, and each event is kept once by its id. The twin of `ActivityStream` of `web/src/activity/stream.ts`; the rounds are asked for by the screen (`refresh(teams:)`, on its polling), and the
/// store keeps nothing outside memory. A team the node refuses the activity (403) is not asked again while the store lives; one whose node does not report it (404) is asked every sixth round.
@MainActor
@Observable
public final class ActivityStreamStore {
    public struct Options: Equatable, Sendable {
        /// How often the screen asks for a round: a gap of six of them between two rounds of a team makes what comes after it the past, not news.
        public var interval: TimeInterval = 10
        /// How far back the first read of a team goes.
        public var firstWindow: TimeInterval = 3_600
        /// How many events are kept.
        public var keep = 1_000
        /// A read that has not answered in this long is a failure of that team: a read that hangs must not stop the rounds.
        public var timeout: TimeInterval = 20

        public init() {}
    }

    /// Everything kept, oldest first.
    public private(set) var events: [TaggedActivity] = []
    /// The events that arrived in the last few seconds of an already running feed: the ones to make a stir about. The first read of a team, and what comes after a long gap, is the past.
    public private(set) var fresh: [TaggedActivity] = []
    /// The teams (`org/team`) whose latest read failed.
    public private(set) var failing: [String] = []
    /// The teams whose node does not report activity (404): their feed is not late, it does not exist yet.
    public private(set) var unreported: [String] = []
    /// The teams that have not been read yet, once: until then what is counted from the events is not the whole.
    public private(set) var pending: [String] = []
    /// The teams whose reads have all failed so far: nothing is known of them, which is not the same as nothing having happened.
    public private(set) var neverRead: [String] = []

    /// A read the node cut at its limit is asked again from where it stopped, at most this many times a round.
    static let maxPages = 5
    /// A team whose node does not report activity is asked again every this many rounds.
    static let unreportedEvery = 6
    /// A gap this many intervals long between two rounds of a team makes what comes after it the past.
    static let gapIntervals = 6.0
    /// How long an event that has just arrived counts as new.
    static let freshSeconds: TimeInterval = 3
    /// The node's `since` is strictly after, and two events may share a time, so the next read starts a second early and the ids dedupe.
    static let overlap: TimeInterval = 1

    @ObservationIgnored private let source: any ActivitySource
    @ObservationIgnored private let now: @Sendable () -> Date
    /// Waits for the time a read may take; a test gives one that does not wait.
    @ObservationIgnored private let sleep: @Sendable (TimeInterval) async throws -> Void
    @ObservationIgnored let options: Options
    @ObservationIgnored private var feeds: [String: ActivityFeed] = [:]
    @ObservationIgnored private var feedCount = 0
    @ObservationIgnored private var failingKeys: Set<String> = []
    @ObservationIgnored private var unreportedKeys: Set<String> = []
    /// The teams whose node refused the viewer the activity (403): the same answer comes at every read.
    @ObservationIgnored private var refusedKeys: Set<String> = []
    /// The teams that have answered once, with events or with the node saying it does not report activity.
    @ObservationIgnored private var readKeys: Set<String> = []
    @ObservationIgnored private var arrivals: [(tagged: TaggedActivity, at: Date)] = []

    public init(
        source: any ActivitySource, options: Options = Options(), now: @escaping @Sendable () -> Date = { Date() },
        sleep: @escaping @Sendable (TimeInterval) async throws -> Void = { try await Task.sleep(for: .seconds($0)) }
    ) {
        self.source = source
        self.options = options
        self.now = now
        self.sleep = sleep
    }

    /// How many ids of events are remembered, for a test: the ones of the events kept, once there are many more than that.
    var rememberedCount: Int { feeds.values.flatMap(\.seen).count }

    /// One round of every team, at once. Resolves when all have been read. A team the account no longer lists is dropped with its events.
    /// The teams the store is following (`org/team`): those of the last `refresh(teams:)`. A team asked about that is not among them has not been asked for yet, so that nothing is known of it.
    public var followed: [String] { feeds.keys.sorted() }

    public func refresh(teams: [StreamTeam]) async {
        follow(teams)
        let rounds = Set(teams).map { team in Task { await self.round(team) } }
        await withTaskCancellationHandler {
            for round in rounds { await round.value }
        } onCancel: {
            for round in rounds { round.cancel() }
        }
    }

    private func follow(_ teams: [StreamTeam]) {
        let keys = Set(teams.map(\.key))
        for key in keys where feeds[key] == nil {
            feedCount += 1
            feeds[key] = ActivityFeed(id: feedCount)
        }
        for key in feeds.keys where !keys.contains(key) { feeds[key] = nil }
        failingKeys.formIntersection(keys)
        unreportedKeys.formIntersection(keys)
        refusedKeys.formIntersection(keys)
        readKeys.formIntersection(keys)
        events = events.filter { keys.contains("\($0.org)/\($0.team)") }
        arrivals = arrivals.filter { keys.contains("\($0.tagged.org)/\($0.tagged.team)") }
        publish(now: now())
    }

    private func round(_ team: StreamTeam) async {
        let name = team.key
        guard var feed = feeds[name], !feed.isReading, !refusedKeys.contains(name) else { return }
        feed.rounds += 1
        guard !unreportedKeys.contains(name) || feed.rounds % Self.unreportedEvery == 0 else {
            feeds[name] = feed
            return
        }
        feed.isReading = true
        let startedAt = now()
        let isAfterGap = feed.lastRoundAt.map { startedAt.timeIntervalSince($0) > Self.gapIntervals * options.interval } ?? false
        feed.lastRoundAt = startedAt
        let isFirstRead = feed.isFirstRead
        feeds[name] = feed
        let read = await readTeam(team, on: feed.id)
        // A team the account dropped while it was being read has no feed any more, and one it listed again has another: what the read found is no one's, and it clears no mark of the new feed.
        guard feeds[name]?.id == feed.id else { return }
        feeds[name]?.isReading = false
        guard let read else { return }
        let added = read.added
        record(read.outcome, of: name)
        let arrivedAt = now()
        keep(added)
        if !isFirstRead && !isAfterGap { arrivals += added.map { (tagged: $0, at: arrivedAt) } }
        feeds[name]?.isFirstRead = false
        publish(now: arrivedAt)
    }

    /// What a read of a team came to.
    private enum Outcome {
        case read
        case unreported
        case failed(isRefused: Bool)
    }

    private func record(_ outcome: Outcome, of name: String) {
        switch outcome {
        case .read:
            failingKeys.remove(name)
            unreportedKeys.remove(name)
            readKeys.insert(name)
        case .unreported:
            unreportedKeys.insert(name)
            failingKeys.remove(name)
            readKeys.insert(name)
        case .failed(let isRefused):
            failingKeys.insert(name)
            if isRefused { refusedKeys.insert(name) }
        }
    }

    /// The events a read of a team brought that were not kept yet and what it came to, or `nil` when it was cancelled, which says nothing of the team.
    private func readTeam(_ team: StreamTeam, on feedId: Int) async -> (added: [TaggedActivity], outcome: Outcome)? {
        let name = team.key
        var added: [TaggedActivity] = []
        let outcome: Outcome
        do {
            for _ in 0..<Self.maxPages {
                let from = feeds[name]?.cursor.map { $0.addingTimeInterval(-Self.overlap) } ?? now().addingTimeInterval(-options.firstWindow)
                let activity = try await readOnce(team, since: from)
                guard feeds[name]?.id == feedId else { return nil }
                for event in activity.events where feeds[name]?.seen.insert(event.id).inserted == true {
                    added.append(TaggedActivity(org: team.org, team: team.team, event: event))
                }
                feeds[name]?.cursor = (activity.events.last?.at ?? activity.generatedAt).date
                if !activity.isTruncated { break }
            }
            outcome = .read
        } catch where DeskStore.isCancelled(error) {
            return nil
        } catch NodeError.http(let status, _) where status == 404 {
            outcome = .unreported
        } catch {
            if case NodeError.http(let status, _) = error, status == 403 { outcome = .failed(isRefused: true) } else { outcome = .failed(isRefused: false) }
        }
        return (added, outcome)
    }

    /// One read, with the time it may take: when it does not answer in time it is cancelled and counts as a failure of the team.
    private func readOnce(_ team: StreamTeam, since: Date) async throws -> Activity {
        let source = source
        let timeout = options.timeout
        let sleep = sleep
        return try await withThrowingTaskGroup(of: Activity.self) { group in
            group.addTask { try await source.activity(org: team.org, team: team.team, since: since, limit: nil) }
            group.addTask {
                try await sleep(timeout)
                throw NodeError.http(status: 504, message: "The activity did not answer in time.")
            }
            defer { group.cancelAll() }
            guard let first = try await group.next() else { throw CancellationError() }
            return first
        }
    }

    /// Keeps the new events with the old, oldest first, the most recent `keep` of them; the ids remembered are the ones of the events kept once there are many more of them than that.
    private func keep(_ added: [TaggedActivity]) {
        let merged = (events + added).enumerated().sorted { ($0.element.event.at, $0.offset) < ($1.element.event.at, $1.offset) }.map(\.element)
        events = Array(merged.suffix(options.keep))
        guard rememberedCount > options.keep * 2 else { return }
        for key in feeds.keys { feeds[key]?.seen = [] }
        for tagged in events { feeds["\(tagged.org)/\(tagged.team)"]?.seen.insert(tagged.event.id) }
    }

    private func publish(now: Date) {
        arrivals = arrivals.filter { now.timeIntervalSince($0.at) < Self.freshSeconds }
        fresh = arrivals.map(\.tagged)
        failing = failingKeys.sorted()
        unreported = unreportedKeys.sorted()
        pending = feeds.filter { $0.value.isFirstRead }.keys.sorted()
        neverRead = failingKeys.subtracting(readKeys).sorted()
    }
}
