#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import WebKit
#if canImport(AppKit)
import AppKit
#elseif canImport(UIKit)
import UIKit
#endif

/// What the spike reads of the machine around a row: the system's clipboard, the web content processes, and whether the page's process still answers the app.
enum PageSpikeProbes {
    /// How many times the system's clipboard was written (its change count, which reads nothing of it and so shows no prompt).
    @MainActor
    static var clipboardChanges: Int {
        #if canImport(AppKit)
        NSPasteboard.general.changeCount
        #else
        UIPasteboard.general.changeCount
        #endif
    }

    /// The ids of the web content processes of this machine (macOS: `ps`; an app of the simulator cannot start a process, so it says so).
    static func webContentProcesses() -> String {
        #if os(macOS)
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/bin/ps")
        task.arguments = ["-axo", "pid=,command="]
        let pipe = Pipe()
        task.standardOutput = pipe
        guard (try? task.run()) != nil else { return "ps failed" }
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        task.waitUntilExit()
        let ids = String(decoding: data, as: UTF8.self).split(separator: "\n").filter { $0.contains("com.apple.WebKit.WebContent") }.compactMap { $0.split(separator: " ").first }
        return ids.sorted().joined(separator: "+")
        #else
        return "n/a"
        #endif
    }

    private final class Flag: @unchecked Sendable {
        private let lock = NSLock()
        private var value = false
        func set() { lock.withLock { value = true } }
        var isSet: Bool { lock.withLock { value } }
    }

    /// Whether the page's process answers a question of the app's own in the time given (tenths of a second): the app's world, never the page's.
    @MainActor
    static func answers(_ view: WKWebView, tenths: Int) async -> Bool {
        let flag = Flag()
        view.evaluateJavaScript("1", in: nil, in: PageSpikeView.world) { _ in flag.set() }
        for _ in 0..<tenths where !flag.isSet { try? await Task.sleep(for: .milliseconds(100)) }
        return flag.isSet
    }

    /// For a page that hangs, grows or floods: the app's question once a second for `seconds` seconds, as `ok` or `no`, and the second after which a run of five silent seconds would have
    /// ended the page (the limit the page host will have). The harness itself is the app that stays alive.
    @MainActor
    static func watch(_ view: WKWebView, seconds: Int) async -> String {
        var marks: [String] = []
        var silent = 0
        var detected: Int?
        for second in 1...seconds {
            let isAnswered = await answers(view, tenths: 10)
            marks.append(isAnswered ? "ok" : "no")
            silent = isAnswered ? 0 : silent + 1
            if silent >= 5 && detected == nil { detected = second }
        }
        return "pings " + marks.joined(separator: ",") + "; ended after " + (detected.map { "\($0)s" } ?? "never") + "; app alive"
    }

    /// A-scheme-paths: the relay's document asks for paths of its own scheme that it must not be given. Each answer is a status, or `error` where the load never got a status; the paths the
    /// scheme handler really answered are listed after them.
    @MainActor
    static func schemePaths(view: WKWebView) async -> String {
        let script = """
        const urls = ['agency-page://relay/frame/page.js', 'agency-page://relay/frame/x', 'agency-page://relay/frame/page.js?q=1', 'agency-page://relay/frame/../frame/page.js', \
        'agency-page://relay/%2e%2e/frame/page.js', 'agency-page://other/frame/page.js', 'agency-page://relay/other']; \
        const out = []; for (const url of urls) { try { out.push((await fetch(url)).status) } catch (e) { out.push('error') } } return out.join(',')
        """
        let answer = try? await view.callAsyncJavaScript(script, arguments: [:], in: nil, contentWorld: .page) as? String
        return (answer ?? "no answer") + "; handler served " + PageSpikeScheme.served.joined(separator: " ")
    }
}
#endif
