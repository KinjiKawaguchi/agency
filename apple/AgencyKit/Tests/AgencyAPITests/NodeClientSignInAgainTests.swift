import AgencyProtocol
import Foundation
import Testing
@testable import AgencyAPI

/// A node that cannot check the Access token the app holds says so with a 401 and this sentence (`docs/protocol.md`, "Who is let in"). The sign-in runs again and the request goes
/// once more; any other 401, and a 503 of the node that could not read its provider's keys, are not that.
@Suite("NodeClient: the node says to sign in again")
struct NodeClientSignInAgainTests {
    private let phone = Date(timeIntervalSince1970: 1_795_521_000)
    private var again: HTTPResponse { json(#"{"error":"\#(NodeClient.signInAgainMessage)"}"#, status: 401) }

    /// A token that changes when the sign-in has run, and the number of times it ran.
    private final class Account: @unchecked Sendable {
        private let lock = NSLock()
        private var _token = "old-jwt"
        private var _runs = 0
        var token: String { lock.withLock { _token } }
        var runs: Int { lock.withLock { _runs } }
        func signIn(makesToken: Bool) -> Bool {
            lock.withLock { _runs += 1; if makesToken { _token = "new-jwt" }; return makesToken }
        }
    }

    private func client(_ transport: ScriptedTransport, _ account: Account, makesToken: Bool = true) -> NodeClient {
        let phone = phone
        return NodeClient(transport: transport, accessToken: { account.token }, signInAgain: { account.signIn(makesToken: makesToken) }, clock: { phone })
    }

    @Test("the sign-in runs again and the request goes once more with the new token")
    func retried() async throws {
        let transport = ScriptedTransport([("GET /api/me", again), ("GET /api/me", fixture("me"))])
        let account = Account()
        let me = try await client(transport, account).me()
        #expect(me.account.id == "alice")
        #expect(account.runs == 1)
        #expect(transport.requests.map { $0.headers["cf-access-token"] } == ["old-jwt", "new-jwt"], "the token that was refused is not the one sent again")
    }

    @Test("a sign-in that makes no token, or a node that says it again, is a sign-in that ended, and nothing is sent a third time")
    func endsAfterOnce() async throws {
        let noToken = ScriptedTransport([("GET /api/me", again)])
        let first = Account()
        await #expect(throws: NodeError.sessionExpired) { try await client(noToken, first, makesToken: false).me() }
        #expect(first.runs == 1 && noToken.requests.count == 1)

        let twice = ScriptedTransport([("GET /api/me", again), ("GET /api/me", again), ("GET /api/me", fixture("me"))])
        let second = Account()
        await #expect(throws: NodeError.sessionExpired) { try await client(twice, second).me() }
        #expect(second.runs == 1 && twice.requests.count == 2, "the sign-in runs once for a request, and the request is sent twice at most")
    }

    @Test("a client with no one to run the sign-in reads the sentence as a sign-in that ended")
    func noOneToAsk() async throws {
        let transport = ScriptedTransport([("GET /api/me", again)])
        let phone = phone
        let client = NodeClient(transport: transport, accessToken: { "old-jwt" }, clock: { phone })
        await #expect(throws: NodeError.sessionExpired) { try await client.me() }
        #expect(transport.requests.count == 1)
    }

    @Test("a write that is told to sign in again is sent again with the same body, and any other 401 is an answer")
    func writesAndOtherRefusals() async throws {
        let account = Account()
        let write = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("POST /api/push/tokens", again), ("POST /api/push/tokens", json("{}")),
        ])
        _ = try? await client(write, account).registerPushToken(token: "t", environment: "sandbox", label: "iPhone")
        #expect(account.runs == 1)
        let posts = write.requests.filter { $0.method == "POST" }
        #expect(posts.count == 2 && posts[0].body == posts[1].body && posts[1].headers["cf-access-token"] == "new-jwt")

        // A 401 with other words (on an envelope, that the signing device is not the account's) stays an answer, and nothing runs.
        let other = ScriptedTransport([("GET /api/me", json(#"{"error":"device is not the account's"}"#, status: 401))])
        let untouched = Account()
        await #expect(throws: NodeError.http(status: 401, message: "device is not the account's")) { try await client(other, untouched).me() }
        #expect(untouched.runs == 0)
    }

    @Test("a 503 of the node that could not read its provider's keys is a refusal to try again, not a sign-in that ended")
    func keysCannotBeRead() async throws {
        let message = "the sign-in provider's keys cannot be read now; try again in a moment"
        let transport = ScriptedTransport([("GET /api/me", json(#"{"error":"\#(message)"}"#, status: 503))])
        let account = Account()
        await #expect(throws: NodeError.http(status: 503, message: message)) { try await client(transport, account).me() }
        #expect(account.runs == 0)
    }
}
