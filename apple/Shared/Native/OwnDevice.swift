import AgencyModel
import Foundation
#if os(iOS)
import UIKit
#endif

extension Ja.Talk.Refusal.Device {
    /// Which device the app is on, for the words that name it; read on the main actor, where the device is asked.
    @MainActor
    static var current: Ja.Talk.Refusal.Device {
        #if os(macOS)
        .mac
        #else
        UIDevice.current.userInterfaceIdiom == .pad ? .iPad : .iPhone
        #endif
    }
}
