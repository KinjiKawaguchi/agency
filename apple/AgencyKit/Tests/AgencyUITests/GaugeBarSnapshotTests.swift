#if canImport(SwiftUI) && os(macOS)
import SwiftUI
import Testing
@testable import AgencyUI

/// A bar shows its whole (agency#1538): a framed track from 0 to a named end with a tick at each quarter, the fill inside it and never past it, a paler fill to where the pace reaches,
/// a line for a named limit, and the words of 0 and of the end under it. Read from the pixels of a rendering (`Snapshot`): the view starts 16 points in from the top and the left, is
/// 358 wide, and a track is 12 high with its frame on its edge. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Gauge renderings", .serialized)
struct GaugeBarSnapshotTests {
    private static let schemes: [ColorScheme] = [.light, .dark]
    /// The row through the middle of a track that has no names above it.
    private static let middle: CGFloat = 16 + 6

    private func isRed(_ color: [CGFloat]) -> Bool { color[0] > 0.7 && color[1] < 0.4 && color[2] < 0.4 }

    @Test("the track is framed, and the fill stays inside it")
    func framedTrack() {
        for scheme in Self.schemes {
            let result = Snapshot.capture("gauge", GaugeBar(fraction: 0.4, fill: .red, end: "100%", spoken: "40%"), scheme: scheme)
            let pixels = Pixels(result)
            #expect(pixels.isDrawn(16.5, Self.middle), "the frame at the left edge (\(scheme))")
            #expect(pixels.isDrawn(373.5, Self.middle), "and at the right edge (\(scheme))")
            #expect(pixels.isDrawn(200, 16.5) && pixels.isDrawn(200, 27.5), "and along the top and the bottom (\(scheme))")
            #expect(isRed(pixels.at(30, Self.middle)) && isRed(pixels.at(16 + 358 * 0.35, Self.middle)), "the fill is inside the frame (\(scheme))")
            #expect(!isRed(pixels.at(16 + 358 * 0.45, Self.middle)) && !isRed(pixels.at(16 + 358 * 0.9, Self.middle)), "and ends at its share, the rest of the track is empty (\(scheme))")
        }
    }

    @Test("a value past the end fills the frame and no more, and a value below 0 fills nothing")
    func neverPastTheTrack() {
        for scheme in Self.schemes {
            let over = Pixels(Snapshot.capture("gauge-over", GaugeBar(fraction: 1.7, fill: .red, end: "100%", spoken: "170%"), scheme: scheme))
            #expect(isRed(over.at(372.5, Self.middle)), "filled to the frame (\(scheme))")
            #expect(over.isBackground(375.5, Self.middle) && over.isBackground(380, Self.middle), "nothing past the frame (\(scheme))")
            let under = Pixels(Snapshot.capture("gauge-under", GaugeBar(fraction: -0.3, fill: .red, end: "100%", spoken: "0%"), scheme: scheme))
            #expect(!isRed(under.at(30, Self.middle)) && !isRed(under.at(300, Self.middle)), "nothing filled (\(scheme))")
        }
    }

    @Test("there is a tick at each quarter of the track")
    func quarterTicks() {
        for scheme in Self.schemes {
            let pixels = Pixels(Snapshot.capture("gauge-ticks", GaugeBar(fraction: 0, end: "100%", spoken: "0%"), scheme: scheme))
            for quarter in [0.25, 0.5, 0.75] {
                let x = 17 + 356 * quarter
                #expect(pixels.distance(pixels.at(x, Self.middle), pixels.at(x - 6, Self.middle)) > 0.02, "a tick at \(quarter) (\(scheme))")
            }
        }
    }

    @Test("the pace is a paler fill behind the first, between what is used and where it reaches")
    func expectedIsPaler() {
        for scheme in Self.schemes {
            let pixels = Pixels(Snapshot.capture("gauge-expected", GaugeBar(fraction: 0.2, fill: .red, expected: 0.6, end: "100%", spoken: "20%"), scheme: scheme))
            let between = pixels.at(16 + 358 * 0.4, Self.middle)
            let used = pixels.at(30, Self.middle)
            let empty = pixels.at(16 + 358 * 0.8, Self.middle)
            #expect(pixels.distance(between, empty) > 0.02, "something is drawn up to where the pace reaches (\(scheme))")
            #expect(pixels.distance(between, empty) < pixels.distance(used, empty), "and it is paler than the fill (\(scheme))")
        }
    }

    @Test("a limit is a line through the track that reaches above and below it, named above")
    func namedLimit() {
        for scheme in Self.schemes {
            let marked = GaugeBar(fraction: 0.3, fill: .red, marks: [GaugeBar.Mark(fraction: 0.5, name: "Limit")], end: "100%", spoken: "30%")
            let result = Snapshot.capture("gauge-mark", marked, scheme: scheme)
            let pixels = Pixels(result)
            #expect(pixels.isDrawn(195, 16 + 19 - 2), "the line reaches above the track (\(scheme))")
            #expect(pixels.isBackground(160, 16 + 19 - 2), "and only at its place (\(scheme))")
            #expect(pixels.anyDrawn(x: 180...210, y: 18...27), "its name is above the track, centered on the line (\(scheme))")
            #expect(!pixels.anyDrawn(x: 16...150, y: 18...27), "and not at the left of the bar (\(scheme))")
            let unnamed = Snapshot.render(GaugeBar(fraction: 0.3, fill: .red, marks: [GaugeBar.Mark(fraction: 0.5, name: "")], end: "100%", spoken: "30%"), scheme: scheme)
            #expect(abs((result.size.height - unnamed.size.height) - 19) < 0.5, "an unnamed limit keeps no room above the bar (\(scheme))")
        }
    }

    @Test("two limits with the same name are both drawn, each with its name")
    func sameNameTwice() {
        for scheme in Self.schemes {
            let both = GaugeBar(
                fraction: 0.1, fill: .red, marks: [GaugeBar.Mark(fraction: 0.3, name: "Limit"), GaugeBar.Mark(fraction: 0.7, name: "Limit")], end: "100%", spoken: "10%"
            )
            let pixels = Pixels(Snapshot.capture("gauge-same-name", both, scheme: scheme))
            for fraction in [0.3, 0.7] {
                let x = 16 + 358 * fraction
                #expect(pixels.isDrawn(CGFloat(x), 16 + 19 - 2), "the line of the limit at \(fraction) (\(scheme))")
                #expect(pixels.anyDrawn(x: Int(x) - 14...Int(x) + 14, y: 18...27), "and its name above it (\(scheme))")
            }
        }
    }

    @Test("a bar that shows no scale is as high as its track and draws nothing under it")
    func noScale() {
        for scheme in Self.schemes {
            let pixels = Pixels(Snapshot.capture("gauge-no-scale", GaugeBar(fraction: 0.4, end: "100%", showsScale: false, spoken: "40%"), scheme: scheme))
            #expect(!pixels.anyDrawn(x: 16...373, y: 30...40), "neither the start nor the end words (\(scheme))")
            #expect(pixels.isDrawn(16.5, Self.middle), "but the track is still there (\(scheme))")
        }
    }

    @Test("the words of the start and the end stand under the track")
    func scaleWords() {
        for scheme in Self.schemes {
            let pixels = Pixels(Snapshot.capture("gauge-scale", GaugeBar(fraction: 0.4, end: "100%", spoken: "40%"), scheme: scheme))
            #expect(pixels.anyDrawn(x: 16...30, y: 32...46), "the start (\(scheme))")
            #expect(pixels.anyDrawn(x: 340...373, y: 32...46), "the end, at the right (\(scheme))")
            #expect(pixels.isBackground(195, 40), "and nothing between (\(scheme))")
        }
    }
}
#endif
