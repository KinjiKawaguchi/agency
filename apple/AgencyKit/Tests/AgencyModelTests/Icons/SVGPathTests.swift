@testable import AgencyModel
import Foundation
import Testing

@Suite("SVG path")
struct SVGPathTests {
    private func lines(_ d: String) -> [PathSegment] { SVGPath.segments(d) }

    @Test("a move, lines, and a close; numbers after a move are lines")
    func moveLineClose() {
        #expect(lines("M0 0L10 0 10 10z") == [.move(x: 0, y: 0), .line(x: 10, y: 0), .line(x: 10, y: 10), .close])
        #expect(lines("M1 1 2 2") == [.move(x: 1, y: 1), .line(x: 2, y: 2)], "a second pair after M is a line")
        #expect(lines("m1 1 2 2") == [.move(x: 1, y: 1), .line(x: 3, y: 3)], "and after m a relative one")
    }

    @Test("relative and absolute lines, horizontal and vertical")
    func hv() {
        #expect(lines("m1 1h2v3") == [.move(x: 1, y: 1), .line(x: 3, y: 1), .line(x: 3, y: 4)])
        #expect(lines("M1 1H5V7") == [.move(x: 1, y: 1), .line(x: 5, y: 1), .line(x: 5, y: 7)])
        #expect(lines("M1 1h2 3") == [.move(x: 1, y: 1), .line(x: 3, y: 1), .line(x: 6, y: 1)], "a repeated h goes on from where it was")
    }

    @Test("a number may follow another without a space, and be written with a leading dot or a minus")
    func compactNumbers() {
        #expect(lines("M1.5.5-2-3") == [.move(x: 1.5, y: 0.5), .line(x: -2, y: -3)])
        #expect(lines("M10,20,30,40") == [.move(x: 10, y: 20), .line(x: 30, y: 40)])
    }

    @Test("a close returns to the start of the sub-path, for a relative line after it too")
    func closeGoesBack() {
        let segments = lines("M2 2h4v4zl1 1")
        #expect(segments.last == .line(x: 3, y: 3), "after z the current point is the start, (2, 2)")
    }

    @Test("cubic curves, and a smooth one that reflects the last control point")
    func cubics() {
        #expect(lines("M0 0c1 2 3 4 5 6") == [.move(x: 0, y: 0), .cubic(x1: 1, y1: 2, x2: 3, y2: 4, x: 5, y: 6)])
        let smooth = lines("M0 0C0 4 4 4 4 0S8-4 8 0")
        #expect(smooth.last == .cubic(x1: 4, y1: -4, x2: 8, y2: -4, x: 8, y: 0), "the first control point is the reflection of (4, 4) through (4, 0)")
    }

    @Test("a quarter and a half circle arc reach their end and pass through the right points")
    func arcs() throws {
        let half = lines("M0 0a5 5 0 0 1 10 0")
        guard half.count == 3 else { Issue.record("a half turn is two cubic pieces of a quarter each, not \(half.count - 1)"); return }
        guard case .cubic(_, _, _, _, let midX, let midY) = half[1] else { Issue.record("not a curve"); return }
        #expect(abs(midX - 5) < 1e-9 && abs(midY + 5) < 1e-9, "sweep 1 goes over the top (y down), through (5, -5)")
        #expect(half.last == .cubic(x1: half[2].controls.x1, y1: half[2].controls.y1, x2: half[2].controls.x2, y2: half[2].controls.y2, x: 10, y: 0))
        let under = lines("M0 0a5 5 0 0 0 10 0")
        guard case .cubic(_, _, _, _, _, let underY) = under[1] else { Issue.record("not a curve"); return }
        #expect(abs(underY - 5) < 1e-9, "sweep 0 goes under, through (5, 5)")
        let large = lines("M0 0a5 5 0 1 1 5 5")
        #expect(large.count == 4, "a large arc of three quarters is three pieces")
        #expect(lines("M0 0a5 5 0 1 0 5 5").count == 4, "and so is a large one swept the other way, which the angle alone would draw as the small one")
        #expect(lines("M0 0a5 5 0 0 0 5 5").count == 2 && lines("M0 0a5 5 0 0 1 5 5").count == 2, "a small one is a quarter, one piece")
    }

    @Test("a quarter arc bulges to the side its sweep flag says, and a large one to the other")
    func arcSides() {
        // The side of the chord the middle of the curve is on: the sign of the cross product of the chord and the way to the middle.
        func side(_ d: String) -> Double? {
            let segments = lines(d)
            guard segments.count == 2, case .cubic(let x1, let y1, let x2, let y2, let x, let y) = segments[1] else { return nil }
            let middle = ((0 + 3 * x1 + 3 * x2 + x) / 8, (0 + 3 * y1 + 3 * y2 + y) / 8)
            return x * middle.1 - y * middle.0
        }
        #expect((side("M0 0a5 5 0 0 1 5 5") ?? 0) < 0 && (side("M0 0a5 5 0 0 0 5 5") ?? 0) > 0, "sweep 1 bulges one way and sweep 0 the other")
        #expect((side("M0 0a5 5 0 0 1 5 -5") ?? 0) < 0 && (side("M0 0a5 5 0 0 0 -5 5") ?? 0) > 0)
        // A semicircle written large or small is the same arc: only the sweep tells.
        #expect(lines("M0 0a5 5 0 1 1 10 0") == lines("M0 0a5 5 0 0 1 10 0"))
    }

    @Test("the flags of an arc may be written without a separator, as the icon sheet does")
    func arcFlags() {
        let segments = lines("M0 0a3 3 0 012.3-1.9")
        guard case .cubic(_, _, _, _, let x, let y) = segments.last else { Issue.record("no curve"); return }
        #expect(abs(x - 2.3) < 1e-9 && abs(y + 1.9) < 1e-9)
    }

    @Test("a radius too small for the distance is scaled up, and a zero radius is a line")
    func arcRadii() {
        let scaled = lines("M0 0a1 1 0 0 1 10 0")
        guard case .cubic(_, _, _, _, let x, let y) = scaled.last else { Issue.record("no curve"); return }
        #expect(abs(x - 10) < 1e-9 && abs(y) < 1e-9)
        #expect(lines("M0 0a0 5 0 0 1 10 0") == [.move(x: 0, y: 0), .line(x: 10, y: 0)])
    }

    @Test("a path that cannot be read to the end keeps what was read, and nothing crashes")
    func malformed() {
        #expect(lines("M1 1 L") == [.move(x: 1, y: 1)])
        #expect(lines("") == [])
        #expect(lines("L1 1") == [])
        #expect(lines("M1") == [])
    }
}

private extension PathSegment {
    var controls: (x1: Double, y1: Double, x2: Double, y2: Double) {
        if case .cubic(let x1, let y1, let x2, let y2, _, _) = self { return (x1, y1, x2, y2) }
        return (0, 0, 0, 0)
    }
}
