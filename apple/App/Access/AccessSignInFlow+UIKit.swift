import AgencyKit
import AuthenticationServices
import UIKit

extension AccessSignInFlow: ASWebAuthenticationPresentationContextProviding {
    /// The window of a scene that is on screen and in use, the one a sign-in can open over: its key window, or, when none of its windows is key (another window of the app or the
    /// system holds the key), its first visible one; `nil` while there is none (at launch, or with the app in the background).
    var presentationWindow: UIWindow? {
        let windows = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .filter { $0.activationState == .foregroundActive }
            .flatMap(\.windows)
        return windows.first(where: \.isKeyWindow) ?? windows.first(where: { !$0.isHidden })
    }

    var hasPresentationWindow: Bool { presentationWindow != nil }

    nonisolated func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        SystemCallback.onMain { presentationWindow ?? ASPresentationAnchor() }
    }
}
