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

    /// A field of one line: a capsule with a hairline, in place of the system's square-cornered border. A plain field is pressed only where its text is, so a press
    /// anywhere in the capsule asks for the focus that the field is given (`focused`, the one the caller binds to the field). A field that is touched on its own, with no button
    /// beside it, says its least height (`minHeight`).
    /// The hairline is drawn on its own layer: drawn with the field it leaves a short mark outside each end of the capsule when the window is read back as an image.
    func roundField(focused: FocusState<Bool>.Binding, minHeight: CGFloat? = nil) -> some View {
        textFieldStyle(.plain)
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, 10)
            .frame(minHeight: minHeight)
            .background(Theme.card, in: Theme.controlCorner)
            .overlay(Theme.controlCorner.stroke(Theme.hairline).drawingGroup())
            .contentShape(Theme.controlCorner)
            .onTapGesture { focused.wrappedValue = true }
    }
}
#endif
