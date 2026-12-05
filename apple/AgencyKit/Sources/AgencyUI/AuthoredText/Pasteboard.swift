#if canImport(SwiftUI)
import SwiftUI
#if canImport(AppKit)
import AppKit
#elseif canImport(UIKit)
import UIKit
#endif

/// The system pasteboard, for what the app lets a reader copy whole.
enum Pasteboard {
    #if canImport(AppKit)
    /// Puts exactly `text` on the pasteboard, replacing what was there.
    static func copy(_ text: String, to pasteboard: NSPasteboard = .general) {
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }
    #elseif canImport(UIKit)
    static func copy(_ text: String) { UIPasteboard.general.string = text }
    #endif
}
#endif
