#if os(macOS)
import AppKit
import WebKit

/// The Mac host of the process probe: an app with a run loop, which a command line program without one is not, and a window for the page's view. A fourth argument says where the view is put:
/// `shown` (the default, a window on the screen), `offscreen` (a window outside every screen) or `none` (in no window at all), so that a machine without a screen can be read both ways.
@main
enum PageProbeMac {
    @MainActor
    static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let placement = CommandLine.arguments.count > 3 ? CommandLine.arguments[3] : "shown"
        let origin = placement == "offscreen" ? NSPoint(x: -20_000, y: -20_000) : NSPoint(x: 0, y: 0)
        let window = NSWindow(contentRect: NSRect(origin: origin, size: NSSize(width: 390, height: 844)), styleMask: [.titled], backing: .buffered, defer: false)
        if placement != "none" { window.orderFrontRegardless() }
        PageProbeCore.closeHost = {
            window.orderOut(nil)
            window.close()
        }
        Task { @MainActor in
            await PageProbeCore.run(arguments: CommandLine.arguments) { view in
                view.frame = NSRect(x: 0, y: 0, width: 390, height: 844)
                if placement != "none" { window.contentView?.addSubview(view) }
            }
        }
        app.run()
    }
}
#endif
