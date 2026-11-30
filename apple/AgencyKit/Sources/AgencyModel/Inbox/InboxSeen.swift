import Foundation
import Observation

/// Where the replies the owner has seen are kept between launches, for one home node: for each request, how many replies it had.
public protocol InboxSeenStorage: Sendable {
    func load() -> [String: Int]
    func save(_ seen: [String: Int])
}

/// Nothing is kept: for tests and renderings that do not need a device's memory.
public struct NoInboxSeenStorage: InboxSeenStorage {
    public init() {}
    public func load() -> [String: Int] { [:] }
    public func save(_ seen: [String: Int]) {}
}

/// Which replies of the requests the owner has looked at, so that the inbox can mark a request that has a new one and the mark goes when the
/// request is opened. A request met for the first time is taken as read up to what it holds: only what comes after counts as new.
@MainActor
@Observable
public final class InboxSeen {
    public private(set) var counts: [String: Int]
    @ObservationIgnored private let storage: any InboxSeenStorage

    public init(storage: any InboxSeenStorage = NoInboxSeenStorage()) {
        self.storage = storage
        counts = storage.load()
    }

    /// How many replies of the request the owner has not seen. Nothing for a request not met yet.
    public func unread(for item: DeskItem) -> Int {
        guard let seen = counts[item.id] else { return 0 }
        return max(0, item.replyCount - seen)
    }

    /// The owner looked at the request: every reply it holds is seen.
    public func markSeen(_ item: DeskItem) {
        guard counts[item.id] != item.replyCount else { return }
        counts[item.id] = item.replyCount
        storage.save(counts)
    }

    /// The requests the desk was read with. One met for the first time is read up to now; and when every team was read, a request that is gone
    /// (decided, or no longer the owner's) is forgotten, so that what is kept does not grow.
    public func observe(_ items: [DeskItem], isComplete: Bool) {
        var next = counts
        for item in items where next[item.id] == nil { next[item.id] = item.replyCount }
        if isComplete {
            let ids = Set(items.map(\.id))
            next = next.filter { ids.contains($0.key) }
        }
        guard next != counts else { return }
        counts = next
        storage.save(counts)
    }

    /// The owner left the home node: what was kept for it goes.
    public func forget() {
        counts = [:]
        storage.save([:])
    }
}
