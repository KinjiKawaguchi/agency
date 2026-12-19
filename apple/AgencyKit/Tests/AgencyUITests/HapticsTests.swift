#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

@Suite("The haptics of the app are the system's")
struct HapticsTests {
    @Test("each kind is the system's feedback of that name")
    func kinds() {
        #expect(HapticKind.selection.system == .selection)
        #expect(HapticKind.success.system == .success)
        #expect(HapticKind.error.system == .error)
        #expect(HapticKind.start.system == .start)
        #expect(HapticKind.stop.system == .stop)
    }
}
#endif
