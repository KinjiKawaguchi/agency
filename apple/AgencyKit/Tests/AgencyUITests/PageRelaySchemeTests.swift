#if canImport(WebKit) && canImport(SwiftUI)
import Foundation
import Testing
import WebKit
@testable import AgencyUI

/// A task of the scheme handler that keeps what it was given, so that the handler's answer is read without a web view's help: WebKit hands a navigation delegate a plain `NSURLResponse` for
/// a scheme that is not http, so the status of an answer cannot be read from a load (agency#4111).
final class SchemeTaskDouble: NSObject, WKURLSchemeTask, @unchecked Sendable {
    let request: URLRequest
    private let lock = NSLock()
    private var seen: (responses: [URLResponse], bodies: [Data], finishes: Int, failures: Int) = ([], [], 0, 0)

    init(_ url: String) { request = URLRequest(url: URL(string: url)!) }

    func didReceive(_ response: URLResponse) { lock.withLock { seen.responses.append(response) } }
    func didReceive(_ data: Data) { lock.withLock { seen.bodies.append(data) } }
    func didFinish() { lock.withLock { seen.finishes += 1 } }
    func didFailWithError(_ error: any Error) { lock.withLock { seen.failures += 1 } }

    var responses: [URLResponse] { lock.withLock { seen.responses } }
    var bodies: [Data] { lock.withLock { seen.bodies } }
    var finishes: Int { lock.withLock { seen.finishes } }
    var failures: Int { lock.withLock { seen.failures } }
    var status: Int? { (responses.first as? HTTPURLResponse)?.statusCode }
    var type: String? { (responses.first as? HTTPURLResponse)?.value(forHTTPHeaderField: "Content-Type") }
}

@MainActor
@Suite("The page relay's scheme handler answers each task once, with the status and the bytes")
struct PageRelaySchemeTests {
    private func run(_ url: String) -> SchemeTaskDouble {
        let task = SchemeTaskDouble(url)
        PageRelayScheme(files: PageRelayCases.files).webView(WKWebView(frame: .zero), start: task)
        return task
    }

    @Test("the two files are 200 with their type and bytes, and the task is finished once")
    func served() {
        for (url, type, body) in [("agency-page://relay/frame/page.html", "text/html; charset=utf-8", PageRelayCases.page), ("agency-page://relay/frame/page.js", "text/javascript; charset=utf-8", PageRelayCases.script)] {
            let task = run(url)
            #expect(task.status == 200 && task.type == type && task.bodies == [body] && task.finishes == 1 && task.failures == 0, "\(url)")
        }
    }

    @Test("every other address is a 404 with no body, and the task is finished once")
    func notServed() {
        for url in PageRelayCases.notServed {
            let task = run(url)
            #expect(task.status == 404 && task.type == nil && task.bodies.allSatisfy(\.isEmpty) && task.finishes == 1 && task.failures == 0, "\(url)")
        }
    }

    @Test("a stop of a task changes nothing")
    func stopped() {
        let task = SchemeTaskDouble("agency-page://relay/frame/page.js")
        let handler = PageRelayScheme(files: PageRelayCases.files)
        handler.webView(WKWebView(frame: .zero), stop: task)
        #expect(task.finishes == 0 && task.responses.isEmpty)
    }
}
#endif
