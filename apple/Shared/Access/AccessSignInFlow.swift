import AgencyAPI
import AgencyKit
import AgencyModel
import AuthenticationServices
import Foundation

/// Signs the owner in to Cloudflare Access for any home node, in the system's web authentication session, which runs in
/// Safari's context, where passkeys and password managers work, and keeps the resulting Access token in the Keychain.
///
/// The session starts on the node's handoff route with a challenge, and the node returns a single-use code (never the
/// token) to a universal link on its own host when the build has an associated domain for it, or to the app's custom
/// scheme for any other host. The app redeems the code at that node with a verifier that never left it, and only then has
/// the token (`SignInExchange`).
@MainActor
final class AccessSignInFlow: NSObject {
    enum Outcome {
        case signedIn
        /// The owner closed the sheet.
        case canceled
        /// The session could not run (the node is not on https), or the node does not take part in the exchange.
        case unavailable
        /// The app had no window on screen to open the sign-in over, within `windowWait`: the owner is told, and a tap starts it again.
        case noWindow
    }

    /// What the build has in its associated domains (`AGENCY_ASSOCIATED_HOST` and the second one, each a host or a
    /// `*.` wildcard), by the Info keys that `project.yml` fills.
    static var configuredAssociatedHosts: [String] {
        guard let listed = Bundle.main.object(forInfoDictionaryKey: "AgencyAssociatedHosts") as? String else { return [] }
        return listed.split(whereSeparator: \.isWhitespace).map(String.init).filter { $0 != "agency.invalid" }
    }

    /// How long a sign-in waits for a window to open over before it says there was none.
    static let windowWait = Duration.seconds(15)

    private let homeNode: HomeNodeURL
    private let associatedHosts: [String]
    private let tokens: AccessTokenStore
    private var session: ASWebAuthenticationSession?
    /// Runs when a sign-in has made a new token, whoever asked for the sign-in.
    var didSignIn: (@MainActor () async -> Void)?
    /// One sign-in at a time: the launch asks for one and a tap, or a read the node refused, may ask for another before it ends.
    private let flight = OneAtATime<Outcome>()

    init(homeNode: HomeNodeURL, tokens: AccessTokenStore, associatedHosts: [String] = AccessSignInFlow.configuredAssociatedHosts) {
        self.homeNode = homeNode
        self.tokens = tokens
        self.associatedHosts = associatedHosts
    }

    /// Runs one sign-in: the owner signs in to Access in the system session, the code it returns is redeemed at this node,
    /// and the token goes to the Keychain under this node's host. A call that comes while one runs waits for it and gets its outcome.
    func signIn() async -> Outcome {
        await flight.run { [self] in await runSignIn() }
    }

    private func runSignIn() async -> Outcome {
        guard let exchange = SignInExchange(homeNode: homeNode, associatedHosts: associatedHosts), exchange.host == homeNode.host else {
            return .unavailable
        }
        do {
            let callback = try await authenticate(exchange)
            let code = try exchange.code(from: callback)
            // Redeemed at the node it was made for, and nowhere else: the client is this node's.
            let client = NodeClient(transport: URLSessionTransport(homeNode: homeNode), accessToken: { nil }, clientIdentity: ClientIdentity.current())
            let jwt = try await exchange.redeem(code: code, using: client)
            tokens.save(try AccessHandoff.token(fromJWT: jwt, host: exchange.host, now: Date()))
            await didSignIn?()
            return .signedIn
        } catch let error as ASWebAuthenticationSessionError where error.code == .canceledLogin {
            return .canceled
        } catch is WaitUntil.TimedOut {
            return .noWindow
        } catch {
            return .unavailable
        }
    }

    /// Forgets the sign-in of the home node: the token. The session in Safari is left alone.
    func forget() {
        tokens.clear()
    }

    private func authenticate(_ exchange: SignInExchange) async throws -> URL {
        let callback: ASWebAuthenticationSession.Callback
        if let scheme = exchange.callbackScheme {
            callback = .customScheme(scheme)
        } else if let host = exchange.callbackHost {
            callback = .https(host: host, path: exchange.callbackPath)
        } else {
            throw SignInExchangeError.notTheCallback
        }
        guard let startURL = exchange.startURL else { throw SignInExchangeError.cannotStart }
        // The session is refused when there is no window to present it in (the sign-in the launch asks for comes before the first one is on screen), so it starts when there is one.
        try await WaitUntil.ready(timeout: Self.windowWait) { hasPresentationWindow }
        defer { session = nil }
        return try await withCheckedThrowingContinuation { continuation in
            // The completion handler and a `start()` that answers `false` can both report the same failure; the continuation takes the first.
            let once = ResumeOnce(continuation)
            // The system calls the handler on a thread that is not the main one, so it must not be a closure of this main-actor type.
            let session = ASWebAuthenticationSession(url: startURL, callback: callback, completionHandler: SystemCallback.anywhere { url, error in
                if let url {
                    once.resume(returning: url)
                } else {
                    once.resume(throwing: error ?? SignInExchangeError.notTheCallback)
                }
            })
            session.presentationContextProvider = self
            self.session = session
            if !session.start() {
                once.resume(throwing: SignInExchangeError.notTheCallback)
            }
        }
    }
}
