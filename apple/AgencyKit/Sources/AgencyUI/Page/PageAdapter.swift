#if canImport(WebKit)
import AgencyModel
import Foundation
import WebKit

/// What carries the relay's words from the page's web view to the app: a script in a world of the app's own, on the main frame (the relay's window), and the handler it posts to. The script forwards a
/// message only when it comes from that window itself (`event.source === window`) and is exactly one of the four words (`PageRelayWord`), or one of the two words about the drawn page followed by what it
/// is about (`PageNews`), within the longest such message; a word that the page sends from its frame has another source and is dropped there. The handler reads what arrives again, as
/// `PageRelayWord(from:)` and `PageNewsGate` do, so that a message that is neither is no word even if the script were changed.
@MainActor
final class PageAdapter: NSObject, WKScriptMessageHandler {
    static let name = "agencyPage"
    static let world = WKContentWorld.world(name: "agency-page-adapter")

    /// The script, with the four words from `PageRelayWord`.
    static var source: String {
        """
        (function () {
          var words = \(PageRelayWord.json);
          var about = \(PageNewsGate.json);
          var most = \(PageNews.mostCharacters);
          function isAbout(data) {
            return data.length <= most && about.some(function (word) { return data.indexOf(word) === 0; });
          }
          addEventListener('message', function (event) {
            if (event.source !== window || typeof event.data !== 'string') return;
            if (words.indexOf(event.data) < 0 && !isAbout(event.data)) return;
            window.webkit.messageHandlers.\(name).postMessage(event.data);
          });
        })();
        """
    }

    private let onWord: @MainActor (PageRelayWord) -> Void
    private let onNews: @MainActor (PageNews) -> Void
    private var gate = PageNewsGate()

    init(onWord: @escaping @MainActor (PageRelayWord) -> Void, onNews: @escaping @MainActor (PageNews) -> Void = { _ in }) {
        self.onWord = onWord
        self.onNews = onNews
    }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.frameInfo.isMainFrame else { return }
        if let word = PageRelayWord(from: message.body) {
            gate.hear(word)
            onWord(word)
        } else if let text = message.body as? String, let news = gate.taking(text) {
            onNews(news)
        }
    }

    /// Puts the adapter on a controller: its script on the main frame at the start of the document, and its handler in its world.
    func install(on controller: WKUserContentController) {
        controller.addUserScript(WKUserScript(source: Self.source, injectionTime: .atDocumentStart, forMainFrameOnly: true, in: Self.world))
        controller.add(self, contentWorld: Self.world, name: Self.name)
    }
}
#endif
