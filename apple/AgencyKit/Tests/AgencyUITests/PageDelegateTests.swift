#if canImport(WebKit) && canImport(SwiftUI)
import Foundation
import Testing
import WebKit
@testable import AgencyUI

/// What the app answers when a page's web view asks (agency#4111), each answer called through the protocol it belongs to, since the compiler reports some of these as "nearly matching" the requirement and
/// a call through the class would hide a handler that is never called.
@MainActor
@Suite("Every answer to a page is a refusal, given at once")
struct PageDelegateTests {
    /// The stand-ins below are made without WebKit's own storage, and freeing one crashes the process, so each is kept for the rest of the run.
    @MainActor
    enum Kept {
        private static var objects: [AnyObject] = []
        static func keep<T: AnyObject>(_ object: T) -> T {
            objects.append(object)
            return object
        }
    }

    final class Frame: WKFrameInfo {
        private let main: Bool
        init(isMainFrame: Bool) { main = isMainFrame; super.init(); MainActor.assumeIsolated { _ = Kept.keep(self) } }
        override var isMainFrame: Bool { main }
    }

    final class Action: WKNavigationAction {
        private let address: URL
        private let frame: Frame?
        /// A nil `isMainFrame` is a navigation with no target frame, as one that asks for a new window has.
        init(address: String, isMainFrame: Bool?) {
            self.address = URL(fileURLWithPath: "/")
            frame = isMainFrame.map { Frame(isMainFrame: $0) }
            super.init()
            textAddress = address
            MainActor.assumeIsolated { _ = Kept.keep(self) }
        }
        var textAddress = ""
        override var request: URLRequest { URLRequest(url: URL(string: textAddress) ?? address) }
        override var targetFrame: WKFrameInfo? { frame }
    }

    final class Response: WKNavigationResponse {
        private let isShown: Bool
        init(canShow: Bool) { isShown = canShow; super.init(); MainActor.assumeIsolated { _ = Kept.keep(self) } }
        override var canShowMIMEType: Bool { isShown }
    }

    final class Events: @unchecked Sendable {
        private let lock = NSLock()
        private var seen: [PageDelegate.Event] = []
        func add(_ event: PageDelegate.Event) { lock.withLock { seen.append(event) } }
        var all: [PageDelegate.Event] { lock.withLock { seen } }
    }

    private func make() -> (delegate: PageDelegate, events: Events, view: WKWebView) {
        let events = Events()
        return (PageDelegate { events.add($0) }, events, WKWebView(frame: .zero))
    }

    @Test("alert completes at once, confirm answers no, prompt answers nothing")
    func dialogs() {
        let (delegate, _, view) = make()
        let ui: WKUIDelegate = delegate
        let frame = Frame(isMainFrame: true)
        var alerted = false, confirmed: Bool?, prompted: String?? = .some("unset")
        ui.webView?(view, runJavaScriptAlertPanelWithMessage: "m", initiatedByFrame: frame) { alerted = true }
        ui.webView?(view, runJavaScriptConfirmPanelWithMessage: "m", initiatedByFrame: frame) { confirmed = $0 }
        ui.webView?(view, runJavaScriptTextInputPanelWithPrompt: "m", defaultText: "d", initiatedByFrame: frame) { prompted = .some($0) }
        #expect(alerted && confirmed == false && prompted == .some(nil), "alerted \(alerted), confirmed \(String(describing: confirmed)), prompted \(String(describing: prompted))")
        #if os(macOS)
        // `WKOpenPanelParameters` has no initializer Swift may call; the class's own `new` makes one.
        guard let panel = (WKOpenPanelParameters.perform(NSSelectorFromString("new"))?.takeRetainedValue() as? WKOpenPanelParameters).map({ Kept.keep($0) }) else {
            Issue.record("no panel to ask with")
            return
        }
        var chosen: [URL]?? = .some([URL(fileURLWithPath: "/unset")])
        ui.webView?(view, runOpenPanelWith: panel, initiatedByFrame: frame) { chosen = .some($0) }
        #expect(chosen == .some(nil), "a file picker answers nothing: \(String(describing: chosen))")
        #endif
    }

    @Test("no window opens")
    func noWindow() {
        let (delegate, _, view) = make()
        let ui: WKUIDelegate = delegate
        let opened = ui.webView?(view, createWebViewWith: WKWebViewConfiguration(), for: Action(address: "https://example.com/", isMainFrame: false), windowFeatures: Kept.keep(WKWindowFeatures()))
        #expect(opened == .some(nil), "answered, with no view")
    }

    @Test("camera and microphone are denied, each kind")
    func media() {
        let (delegate, _, view) = make()
        let ui: WKUIDelegate = delegate
        // `WKSecurityOrigin` has no initializer Swift may call; the class's own `new` makes one.
        guard let origin = (WKSecurityOrigin.perform(NSSelectorFromString("new"))?.takeRetainedValue() as? WKSecurityOrigin).map({ Kept.keep($0) }) else {
            Issue.record("no origin to ask with")
            return
        }
        for type in [WKMediaCaptureType.camera, .microphone, .cameraAndMicrophone] {
            var decision: WKPermissionDecision?
            ui.webView?(view, requestMediaCapturePermissionFor: origin, initiatedByFrame: Frame(isMainFrame: true), type: type) { decision = $0 }
            #expect(decision == .deny, "\(type.rawValue)")
        }
        #if os(iOS)
        var motion: WKPermissionDecision?
        ui.webView?(view, requestDeviceOrientationAndMotionPermissionFor: origin, initiatedByFrame: Frame(isMainFrame: true)) { motion = $0 }
        #expect(motion == .deny, "device motion is denied")
        #endif
    }

    @Test("a response is shown or cancelled, and is never a download")
    func responses() {
        let (delegate, _, view) = make()
        let navigation: WKNavigationDelegate = delegate
        for (canShow, expected) in [(true, WKNavigationResponsePolicy.allow), (false, .cancel)] {
            var policy: WKNavigationResponsePolicy?
            navigation.webView?(view, decidePolicyFor: Response(canShow: canShow)) { policy = $0 }
            #expect(policy == expected, "canShow \(canShow)")
            #expect(policy?.rawValue != 2, "never a download")
        }
    }

    @Test("the relay's page, then the frame, then every navigation is cancelled and told")
    func navigations() {
        let (delegate, events, view) = make()
        let navigation: WKNavigationDelegate = delegate
        func decide(_ address: String, _ isMainFrame: Bool?) -> WKNavigationActionPolicy? {
            var policy: WKNavigationActionPolicy?
            navigation.webView?(view, decidePolicyFor: Action(address: address, isMainFrame: isMainFrame)) { policy = $0 }
            return policy
        }
        #expect(decide("https://example.com/", true) == .cancel)
        #expect(decide(PageRelayFiles.pageAddress, true) == .allow)
        #expect(decide(PageNavigation.frameAddress, nil) == .cancel, "no target frame: a new window, refused, and the frame's load is not used up")
        #expect(decide(PageNavigation.frameAddress, false) == .allow)
        #expect(decide(PageRelayFiles.pageAddress, true) == .cancel)
        #expect(decide("https://example.com/", false) == .cancel)
        #expect(events.all == [.navigationRefused, .navigationRefused, .navigationRefused, .navigationRefused])
    }

    @Test("a failed load and an ended web process are told, as words")
    func failures() {
        let (delegate, events, view) = make()
        let navigation: WKNavigationDelegate = delegate
        navigation.webView?(view, didFail: nil, withError: URLError(.cancelled))
        navigation.webView?(view, didFailProvisionalNavigation: nil, withError: URLError(.cancelled))
        navigation.webViewWebContentProcessDidTerminate?(view)
        #expect(events.all == [.loadFailed, .loadFailed, .processEnded])
    }
}
#endif
