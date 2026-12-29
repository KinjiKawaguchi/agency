#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The shape of one part of an icon on the 24 by 24 grid, scaled to the rectangle it is given.
struct IconShape: Shape {
    let shape: IconPart.Shape
    /// The width of the grid the shape is drawn on: the icon sheet's, unless a drawing of its own says another.
    var grid: CGFloat = IconDrawing.grid

    func path(in rect: CGRect) -> Path {
        let k = rect.width / grid
        var path = Path()
        switch shape {
        case .circle(let cx, let cy, let r):
            path.addEllipse(in: CGRect(x: (cx - r) * k, y: (cy - r) * k, width: 2 * r * k, height: 2 * r * k))
        case .rect(let x, let y, let width, let height, let radius):
            path.addRoundedRect(in: CGRect(x: x * k, y: y * k, width: width * k, height: height * k), cornerSize: CGSize(width: radius * k, height: radius * k))
        case .path(let segments):
            for segment in segments {
                switch segment {
                case .move(let x, let y): path.move(to: CGPoint(x: x * k, y: y * k))
                case .line(let x, let y): path.addLine(to: CGPoint(x: x * k, y: y * k))
                case .cubic(let x1, let y1, let x2, let y2, let x, let y):
                    path.addCurve(to: CGPoint(x: x * k, y: y * k), control1: CGPoint(x: x1 * k, y: y1 * k), control2: CGPoint(x: x2 * k, y: y2 * k))
                case .close: path.closeSubpath()
                }
            }
        }
        return path.offsetBy(dx: rect.minX, dy: rect.minY)
    }
}

/// One drawing of the owner's icon sheet (agency#1538), at `size` points: 20 in a control, 30 only in a catalog. It is drawn in the current foreground colour, from the same
/// data as the web's and Android's, and is never an SF Symbol. An icon is decoration: the word is the button's (`IconButton`) or the mark's (`StateMark`).
struct Icon: View {
    let drawing: IconDrawing?
    var size: CGFloat = 20
    /// The share of colour the soft fill has: 0.13 on the page, more on a filled button (0.3).
    var softFill: Double?

    init(_ name: IconName, size: CGFloat = 20, softFill: Double? = nil) {
        drawing = IconSheet.drawing(name)
        self.size = size
        self.softFill = softFill
    }

    init(mark: StateMarkName, size: CGFloat = 20) {
        drawing = IconSheet.drawing(mark)
        self.size = size
        softFill = nil
    }

    /// The shapes of the drawing; the sheet has one for every name, so none is drawn only if a symbol were missing from it (a test says none is).
    private var parts: [IconPart] {
        guard let drawing else { return [] }
        return drawing.parts
    }

    var body: some View {
        let k = size / IconDrawing.grid
        ZStack {
            ForEach(Array(parts.enumerated()), id: \.offset) { _, part in
                if let fill = part.fillOpacity {
                    IconShape(shape: part.shape).fill(.foreground.opacity(part.fillOpacity == IconSheet.softFill ? (softFill ?? fill) : fill))
                }
                if part.strokes {
                    IconShape(shape: part.shape).stroke(
                        .foreground, style: StrokeStyle(
                            lineWidth: part.lineWidth * k, lineCap: part.hasRoundEnds ? .round : .butt, lineJoin: part.hasRoundEnds ? .round : .miter, dash: part.dash.map { $0 * k }
                        )
                    )
                }
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

/// An icon-only button: the drawing is 20 points and the touch target 44, and the word is what VoiceOver reads and the pointer shows (the glossary's, the same on the web).
/// Only for an action that can be undone or says itself; deciding, signing and deleting stay word buttons.
struct IconButton: View {
    let name: IconName
    /// What VoiceOver reads and the pointer shows when it is not the icon's own word: a button that does one of two things says the one it does now.
    var word: String?
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Icon(name)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(word ?? Ja.Icon.word(name))
        .help(word ?? Ja.Icon.word(name))
    }
}

/// The mark of what a person or an agent is doing: a filled green dot while working, a ring while idle, a dashed ring while not running (never colour alone). It is 9 points
/// across, with a ring of 1.5 in the colour of the panel around it, and VoiceOver reads its word.
struct StateMark: View {
    let state: StateMarkName
    /// The colour of the panel the mark sits on.
    var ring: AnyShapeStyle = AnyShapeStyle(.background)

    static let diameter: CGFloat = 9
    static let ringWidth: CGFloat = 1.5

    private var tint: Color { state == .working ? .green : .secondary }

    var body: some View {
        ZStack {
            Circle().fill(ring).frame(width: Self.diameter + 2 * Self.ringWidth, height: Self.diameter + 2 * Self.ringWidth)
            // The symbol's dot has a radius of a quarter of its grid: a grid of twice the mark's diameter draws it 9 points across.
            Icon(mark: state, size: Self.diameter * 2).foregroundStyle(tint)
        }
        .accessibilityElement()
        .accessibilityLabel(Ja.Icon.word(state))
    }
}

/// A person's or an agent's icon with its state mark at the bottom right; a mark for a not running one also dims the icon to half. Lists and trees show the mark alone, without words.
struct MarkedIcon: View {
    let name: IconName
    let state: StateMarkName?
    var size: CGFloat = 20
    var ring: AnyShapeStyle = AnyShapeStyle(.background)

    var body: some View {
        Icon(name, size: size)
            .opacity(state == .away ? 0.5 : 1)
            .overlay(alignment: .bottomTrailing) {
                if let state { StateMark(state: state, ring: ring).offset(x: StateMark.diameter / 2 - 1, y: StateMark.diameter / 2 - 1) }
            }
            .accessibilityElement(children: .combine)
            .accessibilityLabel(state.map { Ja.Icon.word(name) + "、" + Ja.Icon.word($0) } ?? Ja.Icon.word(name))
    }
}
#endif
