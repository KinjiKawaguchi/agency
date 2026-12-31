#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

private struct SeeUnitKey: EnvironmentKey {
    static let defaultValue: (@MainActor (UnitRoute) -> Void)? = nil
}

extension EnvironmentValues {
    /// Shows a unit on the organization's page of units (the link チームのページで見る of a request the node filed for a broken rule); `nil` where the app offers no such page.
    var seeUnit: (@MainActor (UnitRoute) -> Void)? {
        get { self[SeeUnitKey.self] }
        set { self[SeeUnitKey.self] = newValue }
    }
}

extension View {
    /// Gives the screens below the way to show a unit on the organization's page of units; `nil` offers no link.
    public func seeUnit(_ open: (@MainActor (UnitRoute) -> Void)?) -> some View {
        environment(\.seeUnit, open)
    }
}
#endif
