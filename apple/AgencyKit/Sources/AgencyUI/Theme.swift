#if canImport(SwiftUI)
import SwiftUI

/// Spacing, colors and the flat rules shared by the screens (the owner's design rules, agency#1538): no frame, fill or shadow on a section (a hairline and space tell
/// sections apart), two corners, a notice as a thin rule at its left, a selected row as a rule and a light fill. Colors come from the system, so light and dark and the
/// user's accent follow the device.
enum Theme {
    static let gutter: CGFloat = 16
    static let spacing: CGFloat = 12
    /// The corner of what is pressed or typed on one line (a button, a chip, a tag, an icon button, a one-line field): fully round, a capsule.
    static let controlCorner = Capsule()
    /// The corner of what holds more (a panel, a multi-line field, a bubble, a sheet, a notice that has a frame): 20 points.
    static let panelCorner: CGFloat = 20
    /// The small rounding that belongs to neither: the fill and rule of the selected row, and the track and stripe of a bar. They are not controls or panels.
    static let rowCorner: CGFloat = 4
    static let barCorner: CGFloat = 2
    /// The width of the rule at the left of a notice and of a selected row.
    static let ruleWidth: CGFloat = 3
    /// The thickness of the line under the tab that is shown.
    static let underline: CGFloat = 2
    /// The space a selected row keeps between its rule and its words, and from its edge.
    static let rowInset: CGFloat = 8
    /// The least a control that is touched is high and wide: Apple's 44 points.
    static let minTarget: CGFloat = 44

    /// The width from which a list and the page it opens stand side by side (the units and the talk), and below which the page is pushed over the list.
    static let splitFrom: CGFloat = 720

    /// The width from which a task's detail has its properties in a column beside its text, and below which they stand under it; the column's width.
    static let detailBesideFrom: CGFloat = 1000
    static let detailPropertiesWidth: CGFloat = 260

    static let card = Color.primary.opacity(0.06)
    static let hairline = Color.primary.opacity(0.14)
    /// The frame of a gauge's track: darker than a hairline, so that the whole of the bar can be seen.
    static let gaugeFrame = Color.primary.opacity(0.45)
    /// The light fill behind the selected row, a little of the accent.
    static let selectedFill = Color.accentColor.opacity(0.10)
    static let warning = Color.orange
    /// What a plugin says is kept or well: green, as the mock draws it.
    static let good = Color.green
    static let danger = Color.red
}

extension View {
    /// A text that wraps to the width it is given and never makes its screen wider.
    func wrapping() -> some View {
        fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// A section: a hairline above it and space around it, with no frame, fill, shadow or radius.
    func card() -> some View {
        padding(.vertical, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .top) { Theme.hairline.frame(height: 1) }
    }

    /// A row of a list that can be the open one: the selected row has a rule at its left and a light fill, the others only the hairline above and the same room, so that
    /// choosing a row moves nothing.
    func card(selected: Bool) -> some View {
        padding(.vertical, Theme.spacing)
            .padding(.horizontal, Theme.rowInset)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(selected ? Theme.selectedFill : Color.clear, in: RoundedRectangle(cornerRadius: Theme.rowCorner))
            .overlay(alignment: .leading) {
                if selected {
                    Color.accentColor.frame(width: Theme.ruleWidth)
                        .clipShape(UnevenRoundedRectangle(topLeadingRadius: Theme.rowCorner, bottomLeadingRadius: Theme.rowCorner))
                }
            }
            .overlay(alignment: .top) { Theme.hairline.frame(height: 1) }
    }

    /// A post of the reader's own: a rule at its left, in the margin, so that it moves nothing and its words stand where the others' do.
    func ownRule(_ isOwn: Bool) -> some View {
        overlay(alignment: .leading) {
            if isOwn { Color.accentColor.frame(width: Theme.ruleWidth).offset(x: -(Theme.ruleWidth + 5)) }
        }
    }

    /// A notice (a warning, a failure, something to know): a thin rule at its left in its color, and its words beside it, with no box and no tint.
    func notice(_ color: Color) -> some View {
        padding(.vertical, 2)
            .padding(.leading, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .leading) { color.frame(width: Theme.ruleWidth) }
    }
}

/// A small label such as a request's kind: round as a control is, though it is not a button.
struct Tag: View {
    let text: String
    var color: Color = .accentColor

    var body: some View {
        Text(text)
            .font(.caption.weight(.semibold))
            .padding(.horizontal, 8)
            .padding(.vertical, 2)
            .foregroundStyle(color)
            .background(color.opacity(0.14), in: Theme.controlCorner)
            .fixedSize()
    }
}
#endif
