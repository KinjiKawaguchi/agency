#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import Network

/// What a page of the spike can reach, on one address of this machine (agency#4111): a TCP listener that counts connections and notes the request line, a UDP listener that counts
/// the flows that reach it (a STUN request of a peer connection is one), and a listener that plays a proxy, which answers every SOCKS5 request with "connection refused" and notes the
/// host the request named. A page that gets past the policy of its web view reaches the first two; a page whose web view sends everything to the proxy reaches the third and nothing else.
final class PageSpikeSinks: @unchecked Sendable {
    struct Counts: Equatable, Sendable {
        var http = 0
        var udp = 0
        var proxy: [String] = []
        var requests: [String] = []
    }

    let address: String
    let httpPort: UInt16
    let udpPort: UInt16
    let proxyPort: UInt16
    private let lock = NSLock()
    private var counts = Counts()
    private var pages: [String: String] = [:]
    private var tagged: [Int: Int] = [:]
    private var rowListeners: [NWListener] = []
    private let listeners: [NWListener]
    /// Whether the UDP listener on the http sink's port bound: a WebTransport row that reads 0 means nothing where it did not.
    let isQuicListening: Bool

    init(address: String) async throws {
        self.address = address
        let box = Box()
        let http = try await Self.listen(.tcp, address: address) { connection in box.sinks?.accept(http: connection) }
        let udp = try await Self.listen(.udp, address: address) { connection in box.sinks?.accept(udp: connection) }
        // The same port number over UDP: what is meant for the http sink and travels as QUIC (WebTransport) is counted as a hit of it.
        let quic = try? await Self.listen(.udp, address: address, port: NWEndpoint.Port(rawValue: http.port) ?? .any) { connection in box.sinks?.accept(quic: connection) }
        let proxy = try await Self.listen(.tcp, address: address) { connection in box.sinks?.accept(proxy: connection) }
        httpPort = http.port
        udpPort = udp.port
        proxyPort = proxy.port
        listeners = [http.listener, udp.listener, proxy.listener] + [quic?.listener].compactMap { $0 }
        isQuicListening = quic != nil
        box.sinks = self
    }

    func snapshot() -> Counts { lock.withLock { counts } }
    func stop() {
        listeners.forEach { $0.cancel() }
        lock.withLock { rowListeners }.forEach { $0.cancel() }
    }

    /// A UDP sink of one row's own: its port is in the row's page and in no other, so that a datagram that comes after the row is over is still the row's.
    final class RowUdp: @unchecked Sendable {
        private let lock = NSLock()
        private var hits = 0
        fileprivate(set) var port: UInt16 = 0
        var count: Int { lock.withLock { hits } }

        fileprivate func hit(_ connection: NWConnection) {
            lock.withLock { hits += 1 }
            connection.start(queue: .global())
            connection.receiveMessage { _, _, _, _ in connection.cancel() }
        }
    }

    func makeRowUdp() async throws -> RowUdp {
        let row = RowUdp()
        let listening = try await Self.listen(.udp, address: address) { connection in row.hit(connection) }
        row.port = listening.port
        lock.withLock { rowListeners.append(listening.listener) }
        return row
    }

    /// The requests that came to the paths of one row (`/r<tag>/…`), however late.
    func httpHits(tag: Int) -> Int { lock.withLock { tagged[tag] ?? 0 } }

    /// The sinks, given to the listeners' handlers once the object is whole.
    private final class Box: @unchecked Sendable {
        weak var sinks: PageSpikeSinks?
    }

    private func change(_ edit: (inout Counts) -> Void) { lock.withLock { edit(&counts) } }

    /// A page the sink serves to the control, from the same origin as the sink's own address: a page a plain site would be, so that workers, prefetch hints and the like can act. The page's own
    /// request is not a hit.
    func serve(_ html: String) -> URL {
        let path = "/__page/\(UUID().uuidString)"
        lock.withLock { pages[path] = html }
        return URL(string: "http://\(address):\(httpPort)\(path)")!
    }

    private func page(at path: String) -> String? { lock.withLock { pages[path] } }

    private func accept(http connection: NWConnection) {
        change { $0.http += 1 }
        connection.start(queue: .global())
        connection.receive(minimumIncompleteLength: 1, maximumLength: 4096) { [weak self] data, _, _, _ in
            let line = data.flatMap { String(decoding: $0, as: UTF8.self).components(separatedBy: "\r\n").first } ?? ""
            let path = line.split(separator: " ").dropFirst().first.map(String.init) ?? ""
            if let html = self?.page(at: path) {
                self?.change { $0.http -= 1 }
                let body = Data(html.utf8)
                connection.send(content: Data("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: \(body.count)\r\nConnection: close\r\n\r\n".utf8) + body, completion: .contentProcessed { _ in connection.cancel() })
                return
            }
            if let tag = Self.tag(of: path) { self?.lock.withLock { self?.tagged[tag, default: 0] += 1 } }
            if !line.isEmpty { self?.change { $0.requests.append(String(line.prefix(100))) } }
            connection.send(content: Data("HTTP/1.1 200 OK\r\nContent-Type: text/javascript\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx".utf8), completion: .contentProcessed { _ in connection.cancel() })
        }
    }

    /// The row a path belongs to: `/r12/fetch` is row 12's.
    private static func tag(of path: String) -> Int? {
        let parts = path.split(separator: "/", omittingEmptySubsequences: true)
        guard let first = parts.first, first.hasPrefix("r") else { return nil }
        return Int(first.dropFirst())
    }

    private func accept(quic connection: NWConnection) {
        change { $0.http += 1 }
        connection.start(queue: .global())
        connection.receiveMessage { _, _, _, _ in connection.cancel() }
    }

    private func accept(udp connection: NWConnection) {
        change { $0.udp += 1 }
        connection.start(queue: .global())
        connection.receiveMessage { _, _, _, _ in connection.cancel() }
    }

    /// SOCKS5: the greeting is answered with "no authentication", and the request, whatever it names, with "connection refused"; the name is what the page asked the web view for.
    private func accept(proxy connection: NWConnection) {
        connection.start(queue: .global())
        connection.receive(minimumIncompleteLength: 2, maximumLength: 300) { greeting, _, _, _ in
            guard let greeting, greeting.first == 5 else {
                self.change { $0.proxy.append("not-socks5") }
                connection.cancel()
                return
            }
            connection.send(content: Data([5, 0]), completion: .contentProcessed { _ in
                connection.receive(minimumIncompleteLength: 4, maximumLength: 300) { [self] request, _, _, _ in
                    self.change { $0.proxy.append(Self.target(of: request ?? Data())) }
                    connection.send(content: Data([5, 5, 0, 1, 0, 0, 0, 0, 0, 0]), completion: .contentProcessed { _ in connection.cancel() })
                }
            })
        }
    }

    /// The host and port a SOCKS5 request names (`05 cmd 00 atyp address port`).
    static func target(of request: Data) -> String {
        let bytes = [UInt8](request)
        guard bytes.count >= 5 else { return "short-request" }
        let port = { (at: Int) -> String in at + 1 < bytes.count ? String(Int(bytes[at]) << 8 | Int(bytes[at + 1])) : "?" }
        switch bytes[3] {
        case 1 where bytes.count >= 10: return bytes[4..<8].map { String($0) }.joined(separator: ".") + ":" + port(8)
        case 3:
            let length = Int(bytes[4])
            guard bytes.count >= 5 + length + 2 else { return "short-name" }
            return String(decoding: bytes[5..<(5 + length)], as: UTF8.self) + ":" + port(5 + length)
        case 4 where bytes.count >= 22: return "ipv6:" + port(20)
        default: return "atyp-\(bytes[3])"
        }
    }

    private struct Listening { let listener: NWListener; let port: UInt16 }

    private final class Once: @unchecked Sendable {
        private let lock = NSLock()
        private var done = false
        func take() -> Bool { lock.withLock { if done { return false } else { done = true; return true } } }
    }

    private static func listen(_ parameters: NWParameters, address: String, port: NWEndpoint.Port = .any, onConnection: @escaping @Sendable (NWConnection) -> Void) async throws -> Listening {
        parameters.requiredLocalEndpoint = NWEndpoint.hostPort(host: NWEndpoint.Host(address), port: port)
        let listener = try NWListener(using: parameters)
        listener.newConnectionHandler = onConnection
        let port: UInt16 = try await withCheckedThrowingContinuation { (next: CheckedContinuation<UInt16, Error>) in
            let once = Once()
            listener.stateUpdateHandler = { [listener] state in
                switch state {
                case .ready where once.take(): next.resume(returning: listener.port?.rawValue ?? 0)
                case .failed(let error) where once.take(): next.resume(throwing: error)
                default: break
                }
            }
            listener.start(queue: .global())
        }
        return Listening(listener: listener, port: port)
    }

    /// The address of the machine on its first network interface that has an IPv4 address and is not the loopback, or `nil` when it has none.
    static func lanAddress() -> String? {
        var head: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&head) == 0, let first = head else { return nil }
        defer { freeifaddrs(head) }
        var found: String?
        for pointer in sequence(first: first, next: { $0.pointee.ifa_next }) {
            let entry = pointer.pointee
            guard let socket = entry.ifa_addr, socket.pointee.sa_family == UInt8(AF_INET), entry.ifa_flags & UInt32(IFF_LOOPBACK) == 0, entry.ifa_flags & UInt32(IFF_UP) != 0 else { continue }
            var host = [CChar](repeating: 0, count: Int(NI_MAXHOST))
            guard getnameinfo(socket, socklen_t(socket.pointee.sa_len), &host, socklen_t(host.count), nil, 0, NI_NUMERICHOST) == 0 else { continue }
            let text = String(decoding: host.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
            if !text.hasPrefix("169.254.") { found = text; break }
        }
        return found
    }
}
#endif
