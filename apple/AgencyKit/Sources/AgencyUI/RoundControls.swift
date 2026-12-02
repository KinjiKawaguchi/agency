#if canImport(SwiftUI)
import SwiftUI

public extension View {
    /// The shape of every bordered button below it: fully round, as the owner's rule for a control says (agency#1538). Put at the root of a window, and again in a sheet
    /// where the system does not carry it in.
    func roundControls() -> some View {
        buttonBorderShape(.capsule)
    }

    /// A sheet: 20 point corners, and round buttons in it.
    func roundSheet() -> some View {
        presentationCornerRadius(Theme.panelCorner).roundControls()
    }

    /// A field of one line: a capsule with a hairline, in place of the system's square-cornered border.
    func roundField() -> some View {
        textFieldStyle(.plain)
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, 10)
            .background(Theme.card, in: Theme.controlCorner)
            .overlay(Theme.controlCorner.stroke(Theme.hairline))
    }
}
#endif
