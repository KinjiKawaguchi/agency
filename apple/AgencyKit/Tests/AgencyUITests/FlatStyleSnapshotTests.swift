#if canImport(SwiftUI) && os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The flat rules of the redesign (agency#1538), read from the pixels of a rendering: a section is a hairline above it and nothing around it, the selected row is a rule at
/// its left and a light fill and moves nothing, a tag is not a pill, a notice is a rule and no box. `Snapshot` draws the view 16 points in from the top and the left of a
/// 390 point column at a scale of 2, so a point of the view is at (16 + x, 16 + y). With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Flat style renderings", .serialized)
struct FlatStyleSnapshotTests {
    private struct Pixels {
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

        private func distance(_ a: [CGFloat], _ b: [CGFloat]) -> CGFloat { zip(a, b).map { abs($0 - $1) }.reduce(0, +) }
    }

    private static let schemes: [ColorScheme] = [.light, .dark]

    @Test("a section is a hairline above it, with no frame, no fill and no line below")
    func sectionIsFlat() {
        for scheme in Self.schemes {
            let result = Snapshot.capture("flat-section", Text("A section of the screen, with its words").card(), scheme: scheme)
            let pixels = Pixels(result)
            let bottom = result.size.height - 16.5
            #expect(pixels.isDrawn(200, 16.5), "the hairline above it (\(scheme))")
            #expect(pixels.isBackground(16.5, 30), "no frame at its left (\(scheme))")
            #expect(pixels.isBackground(200, 30), "no fill (\(scheme))")
            #expect(pixels.isBackground(200, bottom), "no line below it (\(scheme))")
        }
    }

    @Test("the selected row has a rule at its left and a light fill, the others neither, and choosing one moves nothing")
    func selectedRow() {
        for scheme in Self.schemes {
            let selected = Snapshot.capture("flat-row-selected", Text("A row of the list").card(selected: true), scheme: scheme)
            let plain = Snapshot.capture("flat-row", Text("A row of the list").card(selected: false), scheme: scheme)
            let (on, off) = (Pixels(selected), Pixels(plain))
            #expect(selected.size == plain.size, "the same room, selected or not (\(scheme))")
            #expect(on.isDrawn(17, 30) && on.isDrawn(18, 30), "the rule at its left (\(scheme))")
            #expect(on.isDrawn(200, 30), "the light fill (\(scheme))")
            #expect(off.isBackground(17, 30) && off.isBackground(200, 30), "the others have neither (\(scheme))")
            #expect(on.isBackground(16.25, selected.size.height - 16.25), "the rule is rounded where the fill is, so their corners meet (\(scheme))")
            #expect(off.isDrawn(200, 16.5) && on.isDrawn(200, 16.5), "the hairline above both (\(scheme))")
        }
    }

    @Test("choosing a row moves its words by nothing")
    func wordsStayWhereTheyWere() {
        for scheme in Self.schemes {
            let words = Text("A row of the list").foregroundStyle(Color.red)
            let selected = Pixels(Snapshot.capture("flat-row-words-selected", words.card(selected: true), scheme: scheme))
            let plain = Pixels(Snapshot.capture("flat-row-words", words.card(selected: false), scheme: scheme))
            let (before, after) = (plain.leftEdgeOfRed(rows: 24...40), selected.leftEdgeOfRed(rows: 24...40))
            #expect(before != nil && before == after, "the words begin at \(String(describing: before)) and then at \(String(describing: after)) (\(scheme))")
        }
    }

    @Test("the tab that is shown is underlined in the ink, the others are not, and a hairline runs under all, with no fill")
    func underlineTabs() {
        for scheme in Self.schemes {
            let tabs = UnderlineTabs(items: ["A", "B", "C"], title: { $0 }, selection: .constant("B"))
            let pixels = Pixels(Snapshot.capture("flat-tabs", tabs, scheme: scheme))
            let centers: [CGFloat] = [16 + 59.7, 16 + 179, 16 + 298.3]
            #expect(pixels.isDrawn(centers[1], 16 + 38.5), "the shown tab is underlined (\(scheme))")
            #expect(pixels.at(centers[1], 16 + 38.5) != pixels.at(centers[1], 16 + 39.6), "in the ink, not in the hairline's color (\(scheme))")
            #expect(pixels.isBackground(centers[0], 16 + 38.5) && pixels.isBackground(centers[2], 16 + 38.5), "the others are not (\(scheme))")
            #expect(centers.allSatisfy { pixels.isDrawn($0, 16 + 39.6) }, "one hairline under all (\(scheme))")
            #expect(centers.allSatisfy { pixels.isBackground($0, 16 + 8) }, "no fill and no tray behind a tab (\(scheme))")
        }
    }

    @Test("five long words that do not fit in equal shares are not drawn as a row of equal shares: the row scrolls")
    func tabsThatDoNotFit() {
        // Five words in 358 points: an equal share is 72, and 「メンバーの作業状況」 is about 135 wide, so the equal row does not fit and `ViewThatFits` takes the row that
        // scrolls. This offscreen rendering draws nothing of a `ScrollView`, so the row that scrolls is told here by there being nothing of the tabs in the picture, where
        // an equal row (squeezed, or wider than the picture) would have words and an underline in it; how the scrolled row is laid out is for a screen to show. The control is
        // the three short words above, which do fit and are drawn.
        let words = ["成果", "メンバーの作業状況", "チームの状況", "組織図", "タスク"]
        for scheme in Self.schemes {
            for shown in [0, 1, 4] {
                let pixels = Pixels(Snapshot.capture("flat-tabs-long-\(shown)", UnderlineTabs(items: words, title: { $0 }, selection: .constant(words[shown])), scheme: scheme))
                let drawn = stride(from: CGFloat(16), through: 373, by: 1).contains { x in stride(from: CGFloat(16), through: 54, by: 1).contains { pixels.isDrawn(x, $0) } }
                #expect(!drawn, "no tab of an equal row is drawn (\(scheme), \(words[shown]) shown)")
                #expect(pixels.isDrawn(200, 16 + 39.6), "the hairline is under the whole row all the same (\(scheme))")
            }
        }
    }

    @Test("a tag has small square corners, not the ends of a pill")
    func tagIsNotAPill() {
        for scheme in Self.schemes {
            let result = Snapshot.capture("flat-tag", Tag(text: "Kind", color: .red), scheme: scheme)
            let pixels = Pixels(result)
            #expect(pixels.isBackground(16.25, 16.25), "the very corner is rounded off (\(scheme))")
            #expect(pixels.isDrawn(18, 18), "and the corner is square enough that a point 2 in is inside (\(scheme)); a pill's is not")
        }
    }

    @Test("a notice is a rule in its color at its left, and no box around its words")
    func noticeIsARule() {
        for scheme in Self.schemes {
            let result = Snapshot.capture("flat-notice", Text("Something to know").notice(.red), scheme: scheme)
            let pixels = Pixels(result)
            let rule = pixels.at(17, 24)
            #expect(rule[0] > 0.7 && rule[1] < 0.5 && rule[2] < 0.5, "a red rule at its left (\(scheme)): \(rule)")
            #expect(pixels.isBackground(200, 24), "no tint beside the words (\(scheme))")
            #expect(pixels.isBackground(200, 17), "no frame above it (\(scheme))")
        }
    }

    @Test("a region that failed to load is told by a rule in the failure color")
    func failedRegionHasARule() {
        for scheme in Self.schemes {
            let result = Snapshot.capture("flat-failed", FailedRegion(what: "the costs", why: "the node did not answer"), scheme: scheme)
            let pixels = Pixels(result)
            let rule = pixels.at(17, 24)
            #expect(rule[0] > 0.7 && rule[1] < 0.5 && rule[2] < 0.5, "a red rule at its left (\(scheme)): \(rule)")
            #expect(pixels.isBackground(380 - 16, 24), "no box around it (\(scheme))")
            #expect(result.size.width == Snapshot.phoneWidth)
        }
    }
}
#endif
