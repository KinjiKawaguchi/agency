#if canImport(WebKit) && canImport(Network)
import WebKit

/// The web view of one page. It holds the page's proxy hole, so the hole's port stays held for as long as the view lives, and is let go only when the view is gone: a page that is still being torn
/// down (one that hangs keeps its view until its process lets it go) still has no other program on its proxy port.
final class PageWebView: WKWebView {
    private let hole: PageProxyHole

    init(configuration: WKWebViewConfiguration, hole: PageProxyHole) {
        self.hole = hole
        super.init(frame: .zero, configuration: configuration)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("a page's web view is made by its session")
    }
}
#endif
