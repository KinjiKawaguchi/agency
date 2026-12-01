import AgencyKit
import AgencyModel
import Foundation

/// Runs the Access sign-in again when the node says the token the app holds cannot be checked (`NodeClient.signInAgainMessage`), for every request that waits for it at once:
/// one sign-in, not one for each read the desk made at the same time. A sign-in that makes no new token (the owner closed the sheet, the node does not take part) forgets the
/// old token, so that the requests after it are told there is no sign-in and not sent with a token the node has already refused.
@MainActor
final class SignInRenewal {
    private let signIn: AccessSignInFlow
    private let tokens: AccessTokenStore
    private var running: Task<Bool, Never>?

    init(signIn: AccessSignInFlow, tokens: AccessTokenStore) {
        self.signIn = signIn
        self.tokens = tokens
    }

    /// The node refused the token a sign-in made: it is forgotten, so that the requests after it are told there is no sign-in (the card with the button) and none opens
    /// the sign-in by itself.
    func renewedTokenRefused(_ token: String) {
        if tokens.current()?.value == token { tokens.clear() }
    }

    func run() async -> Bool {
        if let running { return await running.value }
        let task = Task { @MainActor in
            let outcome = await signIn.signIn()
            if outcome != .signedIn { tokens.clear() }
            return outcome == .signedIn
        }
        running = task
        let signedIn = await task.value
        running = nil
        return signedIn
    }
}
