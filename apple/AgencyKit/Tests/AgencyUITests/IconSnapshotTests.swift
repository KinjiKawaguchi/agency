#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The icons of the owner's sheet, drawn from its data (agency#1538), read from the pixels of a rendering: `Snapshot` draws a view 16 points in from the top and the left. With
/// `AGENCY_SNAPSHOT_DIR` set, the catalog of all of them is left as a PNG to look at beside the owner's own (`design-1202-icons/icons-light.png`).
@MainActor
@Suite("Icon renderings", .serialized)
struct IconSnapshotTests {
    private static let schemes: [ColorScheme] = [.light, .dark]

    /// Whether anything is drawn in the box of the icon, and in the ring of one point around it.
    private func ink(_ name: IconName, size: CGFloat = 20, scheme: ColorScheme) -> (inside: Bool, outside: Bool) {
        let pixels = Pixels(Snapshot.render(Icon(name, size: size), scheme: scheme))
        let (low, high) = (16, 16 + Int(size))
        let inside = pixels.anyDrawn(x: low...high - 1, y: low...high - 1)
        var outside = false
        for x in (low - 6)...(high + 5) { for y in (low - 6)...(high + 5) where !(x >= low - 1 && x <= high && y >= low - 1 && y <= high) && pixels.isDrawn(CGFloat(x), CGFloat(y)) { outside = true } }
        return (inside, outside)
    }

    @Test("every icon draws something inside its 20 point box and nothing outside it")
    func drawnInsideItsBox() {
        for scheme in Self.schemes {
            for name in IconName.allCases {
                let result = ink(name, scheme: scheme)
                #expect(result.inside, "\(name) draws nothing (\(scheme))")
                #expect(!result.outside, "\(name) draws outside its box (\(scheme))")
            }
        }
    }

    @Test("the soft fill is a tint on the main shape and not on the rest: a search glass is tinted inside, a close mark has nothing between its strokes")
    func softFill() {
        for scheme in Self.schemes {
            let glass = Pixels(Snapshot.render(Icon(.search, size: 100), scheme: scheme))
            let inside = glass.at(16 + 100 * 10.5 / 24, 16 + 100 * 10.5 / 24)
            let distance = glass.distance(inside, glass.background)
            let isSoft = distance > 0.03 && distance < 0.6
            #expect(isSoft, "the glass is tinted, softly (\(scheme)): \(distance)")
            let close = Pixels(Snapshot.render(Icon(.close, size: 100), scheme: scheme))
            #expect(close.isBackground(16 + 50, 16 + 20), "nothing between the strokes of the close mark (\(scheme))")
            let strong = Pixels(Snapshot.render(Icon(.search, size: 100, softFill: 0.3), scheme: scheme))
            let strongDistance = strong.distance(strong.at(16 + 100 * 10.5 / 24, 16 + 100 * 10.5 / 24), strong.background)
            #expect(strongDistance > distance, "a filled button raises the fill (\(scheme))")
        }
    }

    @Test("the line is 1.5 on the 24 grid: the close mark's stroke is as thick as that, scaled")
    func lineWidth() {
        let pixels = Pixels(Snapshot.render(Icon(.close, size: 96), scheme: .light))
        // The mark is a diagonal; its horizontal slice at the middle row is the line's width over the sine of 45 degrees: 1.5 * 4 / 0.7071 = 8.5 points.
        var run = 0
        for x in stride(from: CGFloat(16), to: 16 + 96, by: 0.5) where pixels.isDrawn(x, 16 + 48) { run += 1 }
        let width = Double(run) * 0.5
        // Soft edges count as drawn, so the slice reads a little wide.
        let isRight = width > 7.5 && width < 10.5
        #expect(isRight, "the slice is \(width) points")
    }

    @Test("the state marks: a solid green dot, a hollow ring, a dashed ring; 9 points across")
    func stateMarks() {
        for scheme in Self.schemes {
            // The ring is the colour of the panel, which here is the page the snapshot draws on.
            let page = AnyShapeStyle(scheme == .dark ? Color(white: 0.08) : Color.white)
            func render(_ state: StateMarkName) -> Pixels { Pixels(Snapshot.render(StateMark(state: state, ring: page).frame(width: 12, height: 12), scheme: scheme)) }
            // The mark is centred on its 12 point box, which sits 16 points in from the corner.
            let centre = (x: CGFloat(16 + 6), y: CGFloat(16 + 6))
            let working: [CGFloat] = render(.working).at(centre.x, centre.y)
            let isGreen = working[1] > working[0] && working[1] > working[2]
            #expect(isGreen, "a green dot (\(scheme)): \(working)")
            let idle = render(.idle)
            #expect(idle.isBackground(centre.x, centre.y), "a ring is hollow (\(scheme))")
            func ringFraction(_ pixels: Pixels) -> Double {
                let radius = 5.25 * 18.0 / 24.0
                let hits = (0..<72).filter { step in
                    let angle = Double(step) / 72 * 2 * Double.pi
                    // Mostly covered by the line: a pixel that only the soft edge of a dash reaches does not count.
                    let sample = pixels.at(centre.x + CGFloat(cos(angle) * radius), centre.y + CGFloat(sin(angle) * radius))
                    return pixels.distance(sample, pixels.background) > 0.4
                }
                return Double(hits.count) / 72
            }
            let whole = ringFraction(idle)
            #expect(whole > 0.95, "the ring is whole (\(scheme)): \(whole)")
            let away = ringFraction(render(.away))
            let isDashed = away > 0.35 && away < 0.8
            #expect(isDashed, "the ring is dashed (\(scheme)): \(away)")
        }
    }

    @Test("a mark sits at the bottom right of the icon, and a not running agent is drawn at half strength")
    func markedIcon() {
        for scheme in Self.schemes {
            let page = AnyShapeStyle(scheme == .dark ? Color(white: 0.08) : Color.white)
            let working = Pixels(Snapshot.render(MarkedIcon(name: .agent, state: .working, size: 40, ring: page).padding(8), scheme: scheme))
            let away = Pixels(Snapshot.render(MarkedIcon(name: .agent, state: .away, size: 40, ring: page).padding(8), scheme: scheme))
            let plain = Pixels(Snapshot.render(MarkedIcon(name: .agent, state: nil, size: 40, ring: page).padding(8), scheme: scheme))
            let corner = 16 + 8 + 36...16 + 8 + 44
            let beyond = 16 + 8 + 42...16 + 8 + 46
            #expect(working.anyDrawn(x: corner, y: corner), "a mark at the bottom right (\(scheme))")
            #expect(!plain.anyDrawn(x: beyond, y: beyond), "none without a state (\(scheme))")
            func darkest(_ pixels: Pixels) -> CGFloat {
                var best: CGFloat = 0
                for x in 24...64 { for y in 24...64 { best = max(best, pixels.distance(pixels.at(CGFloat(x), CGFloat(y)), pixels.background)) } }
                return best
            }
            let dimmed = darkest(away) < darkest(plain) * 0.75
            #expect(dimmed, "a not running agent is dimmed (\(scheme))")
        }
    }

    @Test("the catalog of all the icons, as the owner's sheet shows them")
    func catalog() {
        for scheme in Self.schemes {
            let grid = LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 0), count: 6), spacing: 0) {
                ForEach(IconName.allCases, id: \.rawValue) { IconCell(name: $0) }
            }
            let marks = HStack(spacing: 24) {
                ForEach(StateMarkName.allCases, id: \.self) { MarkedIcon(name: .agent, state: $0, size: 30) }
                MarkedIcon(name: .person, state: .working, size: 30)
            }.padding(.top, 16)
            let result = Snapshot.capture("icons", VStack(spacing: 0) { grid; marks }, scheme: scheme, width: 600)
            #expect(!result.png.isEmpty)
        }
    }
}

private struct IconCell: View {
    let name: IconName

    var body: some View {
        VStack(spacing: 6) {
            Icon(name, size: 30)
            Text(Ja.Icon.word(name)).font(.caption2).foregroundStyle(.secondary).lineLimit(1).minimumScaleFactor(0.6)
        }
        .frame(maxWidth: .infinity, minHeight: 64)
        .overlay(Rectangle().stroke(Theme.hairline, lineWidth: 0.5))
    }
}
#endif
