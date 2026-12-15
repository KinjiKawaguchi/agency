#if os(macOS)
import AppKit
import WebKit

/// The Mac host of the process probe: an app with a run loop, which a command line program without one is not, and a window for the page's view.
@main
enum PageProbeMac {
    @MainActor
    static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 390, height: 844), styleMask: [.titled], backing: .buffered, defer: false)
        window.orderFrontRegardless()
        Task { @MainActor in
            await PageProbeCore.run(arguments: CommandLine.arguments) { view in
                view.frame = NSRect(x: 0, y: 0, width: 390, height: 844)
                window.contentView?.addSubview(view)
            }
        }
        app.run()
    }
}
#endif
