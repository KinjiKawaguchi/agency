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
        private var _token: String? = "old-jwt"
        private var _runs = 0
        private var _refused: [String] = []
        var token: String? { lock.withLock { _token } }
        var runs: Int { lock.withLock { _runs } }
        /// The tokens the node refused after a sign-in had made them.
        var refused: [String] { lock.withLock { _refused } }
        func signIn(makesToken: Bool) -> Bool {
            lock.withLock { _runs += 1; if makesToken { _token = "new-jwt" }; return makesToken }
        }
        /// What the app does: the token the node refused twice is forgotten.
        func refuse(_ token: String) { lock.withLock { _refused.append(token); if _token == token { _token = nil } } }
        func replace(with token: String) { lock.withLock { _token = token } }
    }

    private func again(_ account: Account, makesToken: Bool = true) -> SignInAgain {
        SignInAgain(renew: { account.signIn(makesToken: makesToken) }, renewedTokenRefused: { account.refuse($0) })
    }

    private func client(_ transport: any HTTPTransport, _ account: Account, makesToken: Bool = true) -> NodeClient {
        let phone = phone
        return NodeClient(transport: transport, accessToken: { account.token }, signInAgain: again(account, makesToken: makesToken), clock: { phone })
    }

    /// A transport whose first answer comes after something else made a new token.
    private final class SlowTransport: HTTPTransport, @unchecked Sendable {
        private let lock = NSLock()
        private var sent: [HTTPRequest] = []
        private let account: Account
        private let first: HTTPResponse
        private let then: HTTPResponse
        init(account: Account, first: HTTPResponse, then: HTTPResponse) { (self.account, self.first, self.then) = (account, first, then) }
        var requests: [HTTPRequest] { lock.withLock { sent } }
        func send(_ request: HTTPRequest) async throws -> HTTPResponse {
            let isFirst = lock.withLock { sent.append(request); return sent.count == 1 }
            if isFirst { account.replace(with: "newer-jwt") }
            return isFirst ? first : then
        }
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

    @Test("a token the node refuses after a sign-in made it is forgotten, and no sign-in runs for the requests after it")
    func refusedAgain() async throws {
        let transport = ScriptedTransport([("GET /api/me", again), ("GET /api/me", again)])
        let account = Account()
        let node = client(transport, account)
        await #expect(throws: NodeError.sessionExpired) { try await node.me() }
        #expect(account.runs == 1 && account.refused == ["new-jwt"] && account.token == nil, "the app is told which token, and forgets it")
        // The polls and refreshes after it are told there is no sign-in, and nothing is asked of the node, and nothing runs.
        await #expect(throws: NodeError.notSignedIn) { try await node.me() }
        await #expect(throws: NodeError.notSignedIn) { try await node.me() }
        #expect(account.runs == 1 && transport.requests.count == 2)
    }

    @Test("a refusal that arrives after another request made a new token goes again with that token, with no sign-in of its own")
    func slowRefusal() async throws {
        let account = Account()
        let transport = SlowTransport(account: account, first: again, then: fixture("me"))
        let me = try await client(transport, account).me()
        #expect(me.account.id == "alice")
        #expect(account.runs == 0 && transport.requests.map { $0.headers["cf-access-token"] } == ["old-jwt", "newer-jwt"])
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

    @Test("a 401 is told by its code: signInAgain runs the sign-in whatever its words, and a device's code never does")
    func byCode() async throws {
        let unverified = json(#"{"error":"sign in again: no Cloudflare Access sign-in the node can verify","code":"signInAgain"}"#, status: 401)
        let transport = ScriptedTransport([("GET /api/me", unverified), ("GET /api/me", fixture("me"))])
        let account = Account()
        _ = try await client(transport, account).me()
        #expect(account.runs == 1, "an expired or unverifiable token is a sign-in to make again")

        for code in ["deviceNotListed", "signatureDoesNotMatch"] {
            // The words of the sign-in with a device's code: the code decides, and the device's refusal stays an answer.
            let device = json(#"{"error":"\#(NodeClient.signInAgainMessage)","code":"\#(code)"}"#, status: 401)
            let refused = ScriptedTransport([("GET /api/me", device)])
            let untouched = Account()
            await #expect(throws: NodeError.http(status: 401, message: NodeClient.signInAgainMessage)) { try await client(refused, untouched).me() }
            #expect(untouched.runs == 0, "\(code)")
        }
    }

    @Test("a signed decision told to sign in again is sent once more with the new token, and with no one to sign in it is a sign-in that ended, which a kept decision waits out")
    func decisionIsNotDropped() async throws {
        let envelope = DecisionEnvelope(
            id: "00112233445566778899aabbccddeeff", kind: .answer, org: "acme", team: "app", target: "r-1", text: "後で", choice: nil, account: "alice", at: "2026-11-24T12:00:00Z"
        )
        let decision = SignedDecision(envelope: envelope, signer: "d-1", signature: "c2ln", title: "Make a key?", choiceLabel: nil)
        let session = json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)
        let account = Account()
        let sent = ScriptedTransport([("GET /api/session", session), ("POST /api/orgs/acme/teams/app/envelopes", again), ("POST /api/orgs/acme/teams/app/envelopes", json(#"{"state":"applied"}"#))])
        _ = try? await client(sent, account).submit(decision, org: "acme", team: "app")
        let posts = sent.requests.filter { $0.method == "POST" }
        #expect(account.runs == 1 && posts.count == 2 && posts[0].body == posts[1].body, "the same envelope goes again, once")

        let phone = phone
        let nobody = ScriptedTransport([("GET /api/session", session), ("POST /api/orgs/acme/teams/app/envelopes", again)])
        let bare = NodeClient(transport: nobody, accessToken: { "old-jwt" }, clock: { phone })
        do {
            _ = try await bare.submit(decision, org: "acme", team: "app")
            Issue.record("the node's sentence must not be an answer")
        } catch {
            #expect(error as? NodeError == .sessionExpired)
        }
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
