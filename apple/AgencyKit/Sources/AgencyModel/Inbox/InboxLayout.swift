import Foundation

/// How the inbox is laid out for the width its window has: a phone's one column that goes from the list to a request, a list beside the open request,
/// or three columns with the box to decide in a column of its own. It follows the width and the size class, never the device: an iPad in Split View
/// a third wide is a phone's layout, and a phone in landscape may be wider than 720.
public enum InboxLayout: Equatable, Sendable {
    /// One column: the list, and a request opens over it.
    case phone
    /// The list on the left, the open request beside it.
    case wide
    /// The list, the open request, and the box to decide in a column of its own on the right.
    case veryWide

    /// From this width (in points) the list stands beside the open request.
    public static let wideFrom: CGFloat = 720
    /// From this width the box to decide has a column of its own.
    public static let veryWideFrom: CGFloat = 1400

    /// The width of the list column in each split layout, and of the column of the box to decide.
    public static let listWidth: CGFloat = 340
    public static let veryWideListWidth: CGFloat = 360
    public static let boxWidth: CGFloat = 390

    /// - Parameters:
    ///   - width: the width the inbox has, not the screen's.
    ///   - isCompact: the window's horizontal size class is compact (a narrow Split View, Slide Over): one column whatever the number says.
    public init(width: CGFloat, isCompact: Bool = false) {
        if isCompact || width < Self.wideFrom {
            self = .phone
        } else {
            self = width >= Self.veryWideFrom ? .veryWide : .wide
        }
    }

    /// The list and the open request are side by side.
    public var isSplit: Bool { self != .phone }
    /// The box to decide is in a column of its own, so the bar at the bottom is not needed.
    public var hasBoxColumn: Bool { self == .veryWide }
    /// The width of the list column; none for one column.
    public var listColumnWidth: CGFloat? {
        switch self {
        case .phone: nil
        case .wide: Self.listWidth
        case .veryWide: Self.veryWideListWidth
        }
    }
}

/// Which request is open in a split layout, and what follows a decision: the next one waiting opens.
public struct InboxSelection: Equatable, Sendable {
    public private(set) var itemID: String?

    public init(itemID: String? = nil) { self.itemID = itemID }

    public mutating func select(_ id: String?) { itemID = id }

    /// The stack of the one-column layout: the open request over the list. A split layout has the request beside the list, so nothing is pushed there;
    /// the open request is one value, and the width only says where it is drawn.
    public func stack(in layout: InboxLayout) -> [String] {
        guard !layout.isSplit, let itemID else { return [] }
        return [itemID]
    }

    /// What a change of the stack means: the back button closed the request (or a link opened one). A split layout never pushes, so a change of its stack
    /// says nothing and the open request stays.
    public mutating func follow(stack: [String], in layout: InboxLayout) {
        guard !layout.isSplit else { return }
        itemID = stack.last
    }

    /// Keeps what is open while it is still in the inbox, and lets go of it when it is not (decided, or no longer the owner's).
    public mutating func keep(among items: [DeskItem]) {
        if let itemID, !items.contains(where: { $0.id == itemID }) { self.itemID = nil }
    }
}
