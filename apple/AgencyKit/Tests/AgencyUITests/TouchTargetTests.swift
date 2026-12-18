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
