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
    /// Whether the open request has been among the inbox's items. A request a tapped notification names is not, until the read that has it answers: the desk reads
    /// a team at a time, and what it shows before then is what it last read.
    private var hasBeenListed: Bool
    /// Whether what is open was named from outside, by a notification or a link, and not picked in the inbox.
    private var isNamed = false
    /// The request a notification or a link named that the inbox let go of because it does not hold it: the inbox says why it did not open.
    public private(set) var missingID: String?

    public init(itemID: String? = nil) {
        self.itemID = itemID
        hasBeenListed = false
    }

    /// Opens `id`, or closes what is open with `nil`. `items` are the inbox's now: a request that is not among them (a notification's, newer than the last read) waits for the read.
    public mutating func select(_ id: String?, among items: [DeskItem]) {
        itemID = id
        hasBeenListed = id.map { id in items.contains { $0.id == id } } ?? false
        isNamed = false
        missingID = nil
    }

    /// Opens the request a notification or a link names.
    public mutating func name(_ id: String, among items: [DeskItem]) {
        select(id, among: items)
        isNamed = true
    }

    /// The sentence for the named request the inbox does not hold, none when there is no such request. `isUnread` is whether a team, or the whole inbox, could not
    /// be read, so that the request may be in what is not read.
    public func missingWords(isUnread: Bool) -> String? {
        missingID == nil ? nil : isUnread ? Ja.Inbox.missingUnread : Ja.Inbox.missing
    }

    /// Whether a request is open that is not among `items`: only a read of the desk can say whether it is the owner's.
    public func isAbsent(from items: [DeskItem]) -> Bool {
        guard let itemID, !DecidedKey.isKey(itemID) else { return false }
        return !items.contains { $0.id == itemID }
    }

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
        // Another request on the stack is one the person picked; an empty stack that follows the letting go of a named request says nothing of it.
        if stack.last != itemID { isNamed = false }
        if stack.last != nil, stack.last != itemID { missingID = nil }
        itemID = stack.last
        // What the stack holds is a request the person tapped on a card: it is in the list.
        hasBeenListed = itemID != nil
    }

    /// What opens after a decision of the open request is kept: in a split layout the next request waiting, as the list stands beside it; on a phone the list, where the decided row has left and
    /// the recent decisions show it (the next request would replace the one decided with nothing to say that the decision was kept).
    public static func opens(afterDeciding next: String?, in layout: InboxLayout) -> String? {
        layout.isSplit ? next : nil
    }

    /// Keeps what is open while it is still in the inbox, and lets go of it when it is not (decided, or no longer the owner's). A request that has not been in the inbox yet
    /// is let go of only when the read has ended without it (`isReadEnded`): while the desk is still reading, the team that has it may not have answered.
    public mutating func keep(among items: [DeskItem], isReadEnded: Bool) {
        if let missingID, items.contains(where: { $0.id == missingID }) { self.missingID = nil }
        // A recent decision is read from the node's log, not from the inbox's items: a read of the desk does not close it.
        guard let itemID, !DecidedKey.isKey(itemID) else { return }
        if items.contains(where: { $0.id == itemID }) {
            hasBeenListed = true
        } else if hasBeenListed || isReadEnded {
            if isNamed { missingID = itemID }
            isNamed = false
            self.itemID = nil
            hasBeenListed = false
        }
    }
}
