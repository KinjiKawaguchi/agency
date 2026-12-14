#if canImport(WebKit) && canImport(Network)
import WebKit

/// The web view of one page. It holds the page's proxy hole, so the hole's port stays held for as long as the view lives, and is let go only when the view is gone: a page that is still being torn
/// down (one that hangs keeps its view until its process lets it go) still has no other program on its proxy port.
final class PageWebView: WKWebView {
    private var hole: PageProxyHole?

    /// Gives the view the hole it holds, once, when the session makes it.
    func hold(_ hole: PageProxyHole) {
        self.hole = hole
    }
}
#endif
