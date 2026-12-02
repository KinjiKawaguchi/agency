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

    @Test("a tag is round as a control is: the end of it is a half circle, not a corner")
    func tagIsRound() {
        for scheme in Self.schemes {
            let result = Snapshot.capture("flat-tag", Tag(text: "Kind", color: .red), scheme: scheme)
            let pixels = Pixels(result)
            let middle = 16 + (result.size.height - 32) / 2
            #expect(pixels.isBackground(16.25, 16.25), "the very corner is rounded off (\(scheme))")
            #expect(pixels.isBackground(18, 18), "and a point 2 in from both sides is still outside the curve, which a 3 point corner would not leave (\(scheme))")
            #expect(pixels.isDrawn(17, middle), "while the end of it, halfway down, is filled (\(scheme))")
        }
    }

    @Test("a panel has 20 point corners: a point 4 in from both sides of its corner is still outside the curve, and its straight edge is drawn")
    func panelIsRounded() {
        for scheme in Self.schemes {
            let panel = Text("A panel that holds more than one line of the words it was given, so that it is tall enough to have a straight edge between its corners")
                .padding(Theme.spacing).frame(maxWidth: .infinity)
                .background(Theme.card, in: RoundedRectangle(cornerRadius: Theme.panelCorner))
                .overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Theme.hairline))
            let result = Snapshot.capture("flat-panel", panel, scheme: scheme)
            let pixels = Pixels(result)
            #expect(pixels.isBackground(16.5 + 4, 16.5 + 4), "the corner is curved (\(scheme))")
            #expect(pixels.isDrawn(16.0, result.size.height / 2) && pixels.isDrawn(200, 16.0), "and the edge between the corners is drawn (\(scheme))")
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
