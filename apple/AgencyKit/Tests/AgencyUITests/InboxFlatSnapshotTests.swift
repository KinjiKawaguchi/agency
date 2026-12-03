#if canImport(SwiftUI) && os(macOS)
@testable import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The inbox in the redesign's flat look (agency#1625), read from the pixels of a rendering (`Snapshot` draws the view 16 points in from the top and the left): the kinds are
/// underlined tabs, a post of the reader's own has a rule in the margin that moves nothing, and a banner over the screens has a border and no shadow.
@MainActor
@Suite("Inbox flat renderings", .serialized)
struct InboxFlatSnapshotTests {
    private static let schemes: [ColorScheme] = [.light, .dark]

    @Test("the kinds are underlined tabs: the one shown is underlined, the others are not, and nothing is filled")
    func kindsAreTabs() {
        for scheme in Self.schemes {
            let tabs = InboxKindChips(filter: .constant(.group(InboxKindGroups.standard[0].id)))
            let pixels = Pixels(Snapshot.capture("inbox-kinds", tabs, scheme: scheme))
            let count = CGFloat(InboxKindGroups.standard.count + 1)
            let center: (Int) -> CGFloat = { 16 + 358 / count * (CGFloat($0) + 0.5) }
            #expect(pixels.isDrawn(center(1), 16 + 38.5), "the group shown is underlined (\(scheme))")
            #expect(pixels.isBackground(center(0), 16 + 38.5) && pixels.isBackground(center(2), 16 + 38.5), "the others are not (\(scheme))")
            #expect(pixels.isBackground(center(1), 16 + 8) && pixels.isBackground(center(0), 16 + 8), "no tray and no lifted button behind a tab (\(scheme))")
        }
    }

    @Test("a post of the reader's own has a rule in the margin at its left, and moves nothing")
    func ownPostRule() {
        for scheme in Self.schemes {
            let words = Text("A post of the thread").foregroundStyle(Color.red)
            let own = Pixels(Snapshot.capture("inbox-post-own", words.card().ownRule(true), scheme: scheme))
            let other = Pixels(Snapshot.capture("inbox-post", words.card().ownRule(false), scheme: scheme))
            #expect(own.isDrawn(9.5, 30) && own.isDrawn(10.5, 40), "the rule stands in the margin (\(scheme))")
            #expect(other.isBackground(9.5, 30), "the others have none (\(scheme))")
            #expect(own.leftEdgeOfRed(rows: 24...44) != nil && own.leftEdgeOfRed(rows: 24...44) == other.leftEdgeOfRed(rows: 24...44), "and its words stand where the others' do (\(scheme))")
        }
    }

    @Test("a banner over the screens is told by its fill and a border, with no shadow around it")
    func bannerHasNoShadow() {
        for scheme in Self.schemes {
            let banner = NewsBannerStack(banners: [NewsBanner(kind: .request, text: "A banner", count: 1, destination: .devices)], onOpen: { _ in }, onClose: {})
            let result = Snapshot.capture("inbox-banner", banner, scheme: scheme)
            let pixels = Pixels(result)
            // The stack is inset by the gutter, so its box begins 16 + 16 in from the left and 16 down.
            let (left, midway) = (CGFloat(32), result.size.height / 2)
            #expect(pixels.isDrawn(left, midway), "a border at its edge (\(scheme))")
            #expect(pixels.isBackground(left - 3, midway) && pixels.isBackground(200, result.size.height - 14), "and nothing outside it, no shadow (\(scheme))")
            #expect(pixels.isBackground(left + 0.5, 16.5), "its corners are the panel's 20 points, so the very corner is rounded off (\(scheme))")
            #expect(pixels.isBackground(left + 2, 16 + 2), "and 2 points in is still outside the curve (\(scheme))")
        }
    }
}
#endif
