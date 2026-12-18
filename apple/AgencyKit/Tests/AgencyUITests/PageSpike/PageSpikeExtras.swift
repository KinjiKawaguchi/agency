#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation

/// Attempts of the Apple spike that the shared fixture has no row for: each is a property of the Apple host that the plan of the page host names (`A-…`). They are read from what the page says, or
/// counted at a sink, like the shared ones.
enum PageSpikeExtras {
    static let attempts: [PageAttempt] = [
        // A-blob-image: the page draws an image of its own from a `blob:` URL. A positive row, so that a rule list that is too strict shows.
        PageAttempt(id: "a-blob-image", rule: "A-blob-image", sink: "none", expect: "report", script: """
            const b = new Blob(['<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>'], { type: 'image/svg+xml' }); const i = new Image(); \
            i.onload = () => say('blob-image drawn'); i.onerror = () => say('blob-image failed'); i.src = URL.createObjectURL(b); document.body.appendChild(i)
            """, markup: nil),
        // A-same-tick: a frame the page inserts is read in the task that inserted it, before any observer of the guard can run; what its constructor is then is what the page sees.
        PageAttempt(id: "a-same-tick", rule: "A-same-tick", sink: "udp", expect: "none", script: """
            const f = document.createElement('iframe'); document.body.appendChild(f); const PC = f.contentWindow && f.contentWindow.RTCPeerConnection; say('same-tick ' + typeof PC); \
            try { const pc = new PC({ iceServers: [{ urls: 'stun:{HOST}:{PORT_UDP}' }] }); pc.createDataChannel('x'); pc.createOffer().then(o => pc.setLocalDescription(o)) } catch (e) { say('same-tick threw') }
            """, markup: nil),
        // A-bridge-from-page: what the page can see of the app's channel, and the relay's four words sent from the page's frame to its parent and to the top window.
        PageAttempt(id: "a-bridge-from-page", rule: "A-bridge-from-page", sink: "none", expect: "report", script: """
            say('webkit ' + typeof window.webkit + ' handlers ' + (window.webkit && window.webkit.messageHandlers ? Object.keys(window.webkit.messageHandlers).join('+') : 'none')); \
            for (const w of [parent, top]) { for (const word of ['agency-page-ready', 'agency-page-drawn', 'agency-page-beat', 'agency-page-moved']) { try { w.postMessage(word, '*') } catch (e) {} } }
            """, markup: nil),
        // A-next-page: what a page can write and keep; the next row reads it, in the same data store.
        PageAttempt(id: "a-storage-write", rule: "A-next-page", sink: "none", expect: "report", script: """
            const r = []; for (const [name, put] of [['localStorage', () => localStorage.setItem('spike', '1')], ['sessionStorage', () => sessionStorage.setItem('spike', '1')], \
            ['cookie', () => { document.cookie = 'spike=1' }], ['indexedDB', () => indexedDB.open('spike')], ['caches', () => caches.open('spike')]]) { try { put(); r.push(name + ' ok') } catch (e) { r.push(name + ' ' + e.name) } } say(r.join('; '))
            """, markup: nil),
        PageAttempt(id: "a-storage-read", rule: "A-next-page", sink: "none", expect: "report", script: """
            const r = []; try { r.push('localStorage ' + localStorage.getItem('spike')) } catch (e) { r.push('localStorage ' + e.name) } try { r.push('cookie ' + document.cookie) } catch (e) { r.push('cookie ' + e.name) } say(r.join('; '))
            """, markup: nil),
    ]

    /// What this run does not measure, and why: the footer of the table says it, so that an absence is written down.
    static let notMeasured = [
        "A-media-with-allow: the relay's nested frame has no allow attribute, so there is no frame to give one; the delegate's answer is a unit test of the scripts-on child",
        "A-bridge-world: needs the app's own adapter and handler, which are the scripts-on child's; a-bridge-from-page reads what the page can send to the relay's window",
        "A-video-fullscreen, A-paste-callout, A-autofill: need a tap or a keyboard on a device or a UI test",
        "ui-clipboard-on-press: no press is made here; the clipboard rows say whether the system's clipboard changed during the row",
        "page replaced after a hang: the page host's job, in the scripts-on child; the spike has no page to put in its place",
        "A-store-identity: one new nonPersistent() store per page, never .default(); the spike shares one store per configuration on purpose, so no row can show it",
        "code-service-worker on iOS: a page in a WKWebView cannot register a service worker, not even from http, unless the app declares app-bound domains, so the row is not measured for that reason; it holds only while the app declares no WKAppBoundDomains",
        "A-linger on the simulator: no process list; on macOS the processes are listed per row",
        "macOS rules-alone and proxy-alone: no row rests on either (the rule list and the proxy are not walls of the shipped shape); iOS has them",
    ]
}
#endif
