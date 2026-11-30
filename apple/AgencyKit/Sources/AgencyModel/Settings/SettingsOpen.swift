import Foundation

/// Which row of the settings is open: one value for every width. One column pushes the row over the list (none open is the list); a wider layout draws the list
/// beside the row, and the first row is the one shown while none is chosen. A change of width (rotation, Split View) carries the choice from one to the other.
public struct SettingsOpen: Equatable, Sendable {
    public private(set) var row: SettingsRow?

    public init(row: SettingsRow? = nil) { self.row = row }

    public mutating func select(_ row: SettingsRow?) { self.row = row }

    /// The row drawn beside the list in a split layout: the chosen one, and the first while none is chosen. Nothing in one column, where the list is the screen.
    public func shown(in layout: InboxLayout) -> SettingsRow? {
        guard layout.isSplit else { return nil }
        return row ?? SettingsGroups.first
    }

    /// The stack of one column: the open row over the list. A split layout pushes nothing.
    public func stack(in layout: InboxLayout) -> [SettingsRow] {
        guard !layout.isSplit, let row else { return [] }
        return [row]
    }

    /// What a change of the stack means: the back button closed the row. A split layout never pushes, so a change of its stack says nothing.
    public mutating func follow(stack: [SettingsRow], in layout: InboxLayout) {
        guard !layout.isSplit else { return }
        row = stack.last
    }
}
