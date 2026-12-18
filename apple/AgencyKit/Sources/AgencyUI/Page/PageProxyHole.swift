#if canImport(WebKit) && canImport(Network)
import Foundation
import Network
import WebKit

/// The proxy of a page's data store: a listener of the app's own on a free port of the loopback address, which closes every connection at once. A connection the page's store makes to a host name goes to
/// this port and ends there, and the store has no failover to the network direct; no other program can take the port while the hole is held. What the proxy does not cover (the page's other kinds of
/// traffic) is held by the relay's frame, the page's policy and the content blocker list.
final class PageProxyHole: @unchecked Sendable {
    private let listener: NWListener
    private let counter: Counter
    private let watcher: Watcher
    let port: NWEndpoint.Port

    /// How many connections have come to the port.
    var connections: Int { counter.value }

    private init(listener: NWListener, counter: Counter, watcher: Watcher, port: NWEndpoint.Port) {
        self.listener = listener
        self.counter = counter
        self.watcher = watcher
        self.port = port
    }

    /// Opens the listener and returns once it is ready; `nil` when it cannot be opened, and a page then has no proxy and so no session.
    static func open() async -> PageProxyHole? {
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = NWEndpoint.hostPort(host: NWEndpoint.Host("127.0.0.1"), port: .any)
        guard let listener = try? NWListener(using: parameters) else { return nil }
        let counter = Counter()
        listener.newConnectionHandler = { connection in
            counter.add()
            connection.cancel()
        }
        let once = Once()
        let watcher = Watcher()
        let port: NWEndpoint.Port? = await withCheckedContinuation { next in
            listener.stateUpdateHandler = { [listener] state in
                switch state {
                case .ready where once.take(): next.resume(returning: listener.port)
                case .failed where once.take(), .cancelled where once.take(): next.resume(returning: nil)
                default: watcher.tell(state)
                }
            }
            listener.start(queue: .global())
        }
        guard let port else {
            listener.cancel()
            return nil
        }
        return PageProxyHole(listener: listener, counter: counter, watcher: watcher, port: port)
    }

    deinit { listener.cancel() }

    /// Tells `onLost` once the listener has failed after it was ready: the port is then no longer held by the app, and the page that has it as its proxy must end. A failure that came before `watch`
    /// is told at once.
    func watch(_ onLost: @escaping @Sendable () -> Void) { watcher.set(onLost) }

    /// Whether the app still holds the port: false after the listener failed or was closed.
    var isListening: Bool { !watcher.isOver }

    /// The address of the proxy as a store reads it back.
    var proxyAddress: String { "127.0.0.1:\(port.rawValue)" }

    /// What the listener's state means for a page: only a failure is a loss (the app's own close is a cancel).
    func handle(_ state: NWListener.State) { watcher.tell(state) }

    /// Gives the store this proxy, with no failover.
    @MainActor
    func apply(to store: WKWebsiteDataStore) {
        var proxy = ProxyConfiguration(socksv5Proxy: NWEndpoint.hostPort(host: NWEndpoint.Host("127.0.0.1"), port: port))
        proxy.allowFailover = false
        store.proxyConfigurations = [proxy]
    }

    /// Lets the port go.
    func close() {
        watcher.markOver()
        listener.cancel()
    }

    private final class Counter: @unchecked Sendable {
        private let lock = NSLock()
        private var count = 0

        func add() { lock.withLock { count += 1 } }
        var value: Int { lock.withLock { count } }
    }

    private final class Watcher: @unchecked Sendable {
        private let lock = NSLock()
        private var onLost: (@Sendable () -> Void)?
        private var hasFailed = false
        private var hasEnded = false

        var isOver: Bool { lock.withLock { hasFailed || hasEnded } }

        func markOver() { lock.withLock { hasEnded = true } }

        func set(_ handler: @escaping @Sendable () -> Void) {
            let failed = lock.withLock {
                onLost = handler
                return hasFailed
            }
            if failed { handler() }
        }

        func tell(_ state: NWListener.State) {
            if case .cancelled = state { markOver() }
            guard case .failed = state else { return }
            let handler = lock.withLock {
                hasFailed = true
                return onLost
            }
            handler?()
        }
    }

    private final class Once: @unchecked Sendable {
        private let lock = NSLock()
        private var isTaken = false

        func take() -> Bool {
            lock.withLock {
                defer { isTaken = true }
                return !isTaken
            }
        }
    }
}
#endif
