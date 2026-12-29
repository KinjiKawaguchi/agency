#if canImport(SwiftUI) && os(macOS)
import SwiftUI
import Testing
@testable import AgencyUI

/// What is touched is at least 44 points high and wide (agency#4688). The fold of a unit in the tree is 28 points wide beside the name that opens the unit, so its touch reaches left into
/// the empty indent and never right into the name.
@Suite("A touch target is at least 44 points")
struct TouchTargetTests {
    @Test("the least a target is, is Apple's 44 points")
    func minimum() {
        #expect(Theme.minTarget == 44)
    }

    @Test("an action in a line of words is a small capsule with a hit area of 44 points, and a longer name does not make it smaller")
    @MainActor
    func smallAction() {
        for title in ["登録を解除", "名前を変える"] {
            let size = NSHostingView(rootView: Button(title) {}.buttonStyle(SmallActionStyle())).fittingSize
            #expect(size.height >= Theme.minTarget, "\(title): \(size.height)")
        }
        let capsule = NSHostingView(rootView: Text("登録を解除").font(.footnote.weight(.semibold)).padding(.horizontal, 12).padding(.vertical, 6)).fittingSize
        #expect(capsule.height < Theme.minTarget, "what is drawn is smaller than what is touched")
    }

    @Test("the fold's touch is as wide as a target is, and grows to the left only")
    func foldReach() {
        let mark = CGRect(x: 100, y: 0, width: UnitTreeView.foldWidth, height: Theme.minTarget)
        let touch = ReachLeft(by: Theme.minTarget - UnitTreeView.foldWidth).path(in: mark).boundingRect
        #expect(touch.width == Theme.minTarget)
        #expect(touch.height == Theme.minTarget)
        #expect(touch.maxX == mark.maxX, "the right edge, where the name begins, does not move")
        #expect(touch.minX == mark.minX - (Theme.minTarget - UnitTreeView.foldWidth))
    }
}
#endif
