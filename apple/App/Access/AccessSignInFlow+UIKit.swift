import AgencyKit
import AuthenticationServices
import UIKit

extension AccessSignInFlow: ASWebAuthenticationPresentationContextProviding {
    /// The window of a scene that is on screen and in use, the one a sign-in can open over; `nil` while there is none (at launch, or with the app in the background).
    var presentationWindow: UIWindow? {
        UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .filter { $0.activationState == .foregroundActive }
            .flatMap(\.windows)
            .first(where: \.isKeyWindow)
    }

    var hasPresentationWindow: Bool { presentationWindow != nil }

    nonisolated func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        SystemCallback.onMain { presentationWindow ?? ASPresentationAnchor() }
    }
}
