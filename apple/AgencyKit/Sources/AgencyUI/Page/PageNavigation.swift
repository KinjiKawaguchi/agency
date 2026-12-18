import Foundation

/// Which navigations of a page's web view are allowed: the relay's own page once, then the page's frame (`about:srcdoc`) once, and nothing else, whoever asks (a link, a refresh, a form, a script, a
/// frame). A pure value: each decision returns the next one, so that a table test covers it without a web view.
struct PageNavigation: Equatable, Sendable {
    private(set) var hasLoadedRelay = false
    private(set) var hasLoadedFrame = false

    /// The address the page's frame has while it is drawn from the `srcdoc` attribute.
    static let frameAddress = "about:srcdoc"

    /// Whether to allow a navigation to `address`, in the main frame or in another, and the state after it.
    func deciding(address: String?, isMainFrame: Bool) -> (isAllowed: Bool, next: PageNavigation) {
        if isMainFrame {
            guard !hasLoadedRelay, address == PageRelayFiles.pageAddress else { return (false, self) }
            var next = self
            next.hasLoadedRelay = true
            return (true, next)
        }
        guard hasLoadedRelay, !hasLoadedFrame, address == Self.frameAddress else { return (false, self) }
        var next = self
        next.hasLoadedFrame = true
        return (true, next)
    }
}
