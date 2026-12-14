#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import Network

/// The resolver of the spike's own names (`<where>-<attempt>.probe.example`): a UDP listener on 127.0.0.1:5301, where the runner sends those names (`/etc/resolver/probe.example`, see
/// `.github/workflows/apple-page-spike.yml`). It answers every question with "no such name" and keeps the name of each, so that a row whose sink is a name reads how many times its name was
/// asked for, by the web view or by the system on its behalf.
final class PageSpikeResolver: @unchecked Sendable {
    static let port: UInt16 = 5301
    private let lock = NSLock()
    private var names: [String] = []
    private let listener: NWListener

    init() async throws {
        let parameters = NWParameters.udp
        parameters.requiredLocalEndpoint = NWEndpoint.hostPort(host: "127.0.0.1", port: NWEndpoint.Port(rawValue: Self.port) ?? .any)
        let listener = try NWListener(using: parameters)
        self.listener = listener
        listener.newConnectionHandler = { [weak self] connection in self?.answer(connection) }
        try await withCheckedThrowingContinuation { (next: CheckedContinuation<Void, Error>) in
            let once = Once()
            listener.stateUpdateHandler = { state in
                switch state {
                case .ready where once.take(): next.resume()
                case .failed(let error) where once.take(): next.resume(throwing: error)
                default: break
                }
            }
            listener.start(queue: .global())
        }
    }

    private final class Once: @unchecked Sendable {
        private let lock = NSLock()
        private var done = false
        func take() -> Bool { lock.withLock { if done { return false } else { done = true; return true } } }
    }

    /// How many times a name was asked for since the resolver started.
    func lookups(of name: String) -> Int { lock.withLock { names.filter { $0 == name.lowercased() }.count } }
    var total: Int { lock.withLock { names.count } }
    func stop() { listener.cancel() }

    private func answer(_ connection: NWConnection) {
        connection.start(queue: .global())
        connection.receiveMessage { [weak self] data, _, _, _ in
            guard let data, data.count >= 12 else { connection.cancel(); return }
            self?.lock.withLock { self?.names.append(Self.name(in: data)) }
            var reply = [UInt8](data)
            reply[2] = reply[2] | 0x80
            reply[3] = 0x83
            connection.send(content: Data(reply), completion: .contentProcessed { _ in connection.cancel() })
        }
    }

    /// The name of the first question of a DNS message, in lower case.
    static func name(in message: Data) -> String {
        let bytes = [UInt8](message)
        var labels: [String] = []
        var index = 12
        while index < bytes.count, bytes[index] != 0 {
            let length = Int(bytes[index])
            guard index + 1 + length <= bytes.count else { break }
            labels.append(String(decoding: bytes[(index + 1)..<(index + 1 + length)], as: UTF8.self))
            index += 1 + length
        }
        return labels.joined(separator: ".").lowercased()
    }
}
#endif
