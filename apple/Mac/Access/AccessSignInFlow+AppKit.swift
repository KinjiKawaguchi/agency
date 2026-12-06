import AgencyKit
import AppKit
import AuthenticationServices

extension AccessSignInFlow: ASWebAuthenticationPresentationContextProviding {
    /// The window a sign-in can open over; `nil` while the app has none on screen.
    var presentationWindow: NSWindow? {
        NSApplication.shared.keyWindow ?? NSApplication.shared.windows.first(where: \.isVisible)
    }

    var hasPresentationWindow: Bool { presentationWindow != nil }

    nonisolated func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        SystemCallback.onMain { presentationWindow ?? ASPresentationAnchor() }
    }
}
