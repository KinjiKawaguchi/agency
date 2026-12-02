#if canImport(SwiftUI) && os(macOS)
import AppKit
import SwiftUI
@testable import AgencyUI

/// The pixels of a `Snapshot` rendering, read by point: `Snapshot` draws the view 16 points in from the top and the left of a 390 point column at a scale of 2.
@MainActor
struct Pixels {
    let bitmap: NSBitmapImageRep
    let size: CGSize

    init(_ result: Snapshot.Result) {
        bitmap = NSBitmapImageRep(data: result.png) ?? NSBitmapImageRep()
        size = result.size
    }

    /// The color at a point of the picture, as red, green and blue in 0 to 1.
    func at(_ x: CGFloat, _ y: CGFloat) -> [CGFloat] {
        let color = bitmap.colorAt(x: Int(x * 2), y: Int(y * 2))?.usingColorSpace(.sRGB) ?? .magenta
        return [color.redComponent, color.greenComponent, color.blueComponent]
    }

    /// The page's own color, which nothing is drawn over at the corner.
    var background: [CGFloat] { at(1, 1) }

    func isBackground(_ x: CGFloat, _ y: CGFloat) -> Bool { distance(at(x, y), background) < 0.02 }
    func isDrawn(_ x: CGFloat, _ y: CGFloat) -> Bool { !isBackground(x, y) }

    /// The left edge, in points, of the first red glyph pixel in a band of rows: where a red text begins.
    func leftEdgeOfRed(rows: ClosedRange<Int>) -> CGFloat? {
        var x: CGFloat = 0
        while x < size.width {
            for row in rows {
                let color = at(x, CGFloat(row))
                if color[0] > 0.7 && color[1] < 0.4 && color[2] < 0.4 { return x }
            }
            x += 0.5
        }
        return nil
    }

    func distance(_ a: [CGFloat], _ b: [CGFloat]) -> CGFloat { zip(a, b).map { abs($0 - $1) }.reduce(0, +) }

    /// Whether anything is drawn in a box of the picture, in points.
    func anyDrawn(x: ClosedRange<Int>, y: ClosedRange<Int>) -> Bool {
        for column in x { for row in y where isDrawn(CGFloat(column), CGFloat(row)) { return true } }
        return false
    }
}
#endif
