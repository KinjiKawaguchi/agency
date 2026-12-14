#if canImport(WebKit) && canImport(Network)
import Foundation
import Network
import WebKit

/// The proxy of a page's data store: a listener of the app's own on a free port of the loopback address, which closes every connection at once. A request of the page that got past every other wall
/// is sent to it and meets a connection that ends, so the page reaches nothing, and no other program can take the port while the page lives, because the app holds it. The store is given no failover:
/// a proxy that cannot be used is not a reason to go to the network direct. This is a wall of depth, not the one wall (the relay's frame, the policy and the content blocker list are the others).
final class PageProxyHole: @unchecked Sendable {
    private let listener: NWListener
    let port: NWEndpoint.Port

    private init(listener: NWListener, port: NWEndpoint.Port) {
        self.listener = listener
        self.port = port
    }

    /// Opens the listener and returns once it is ready; `nil` when it cannot be opened, and a page then has no proxy and so no session.
    static func open() async -> PageProxyHole? {
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = NWEndpoint.hostPort(host: NWEndpoint.Host("127.0.0.1"), port: .any)
        guard let listener = try? NWListener(using: parameters) else { return nil }
        listener.newConnectionHandler = { $0.cancel() }
        let once = Once()
        let port: NWEndpoint.Port? = await withCheckedContinuation { next in
            listener.stateUpdateHandler = { [listener] state in
                switch state {
                case .ready where once.take(): next.resume(returning: listener.port)
                case .failed where once.take(), .cancelled where once.take(): next.resume(returning: nil)
                default: break
                }
            }
            listener.start(queue: .global())
        }
        guard let port else {
            listener.cancel()
            return nil
        }
        return PageProxyHole(listener: listener, port: port)
    }

    deinit { listener.cancel() }

    /// Gives the store this proxy, with no failover.
    func apply(to store: WKWebsiteDataStore) {
        var proxy = ProxyConfiguration(socksv5Proxy: NWEndpoint.hostPort(host: NWEndpoint.Host("127.0.0.1"), port: port))
        proxy.allowFailover = false
        store.proxyConfigurations = [proxy]
    }

    /// Lets the port go.
    func close() { listener.cancel() }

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
