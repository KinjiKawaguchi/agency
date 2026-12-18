#if canImport(SwiftUI)
import SwiftUI

/// The button style of a row of a list: the row is filled with the selected row's own fill while a finger is on it, so that the press is seen when the finger lands and not when the
/// conversation opens. The system drops the press when the touch turns into a scroll, and the fill goes with it.
struct PressedRowStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(configuration.isPressed ? Theme.selectedFill : Color.clear)
    }
}
#endif
