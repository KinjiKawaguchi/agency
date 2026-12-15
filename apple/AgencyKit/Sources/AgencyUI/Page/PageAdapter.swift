#if canImport(WebKit)
import Foundation
import WebKit

/// What carries the relay's words from the page's web view to the app: a script in a world of the app's own, on the main frame (the relay's window), and the handler it posts to. The script forwards a
/// message only when it comes from that window itself (`event.source === window`) and is exactly one of the four words (`PageRelayWord`); a word that the page sends from its frame has another source and
/// is dropped there. The handler reads what arrives again, as `PageRelayWord(from:)` does, so that a message that is not one of the four is no word even if the script were changed.
@MainActor
final class PageAdapter: NSObject, WKScriptMessageHandler {
    static let name = "agencyPage"
    static let world = WKContentWorld.world(name: "agency-page-adapter")

    /// The script, with the four words from `PageRelayWord`.
    static var source: String {
        """
        (function () {
          var words = \(PageRelayWord.json);
          addEventListener('message', function (event) {
            if (event.source !== window || typeof event.data !== 'string' || words.indexOf(event.data) < 0) return;
            window.webkit.messageHandlers.\(name).postMessage(event.data);
          });
        })();
        """
    }

    private let onWord: @MainActor (PageRelayWord) -> Void

    init(onWord: @escaping @MainActor (PageRelayWord) -> Void) { self.onWord = onWord }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.frameInfo.isMainFrame, let word = PageRelayWord(from: message.body) else { return }
        onWord(word)
    }

    /// Puts the adapter on a controller: its script on the main frame at the start of the document, and its handler in its world.
    func install(on controller: WKUserContentController) {
        controller.addUserScript(WKUserScript(source: Self.source, injectionTime: .atDocumentStart, forMainFrameOnly: true, in: Self.world))
        controller.add(self, contentWorld: Self.world, name: Self.name)
    }
}
#endif
