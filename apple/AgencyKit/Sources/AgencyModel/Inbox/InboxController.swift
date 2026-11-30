import Foundation
import Observation

/// What the owner has done to the inbox on the screen: the kind chosen, the words and places and drafters, the groups folded, and whether the filters are
/// open. One of it is shared by the parts of the inbox that stand apart in a wide layout (the top that stays, and the list that scrolls).
@MainActor
@Observable
public final class InboxController {
    public var filter: InboxFilter
    public var query: InboxQuery
    public var folds: InboxFolds
    public var isFilterOpen: Bool

    public init(filter: InboxFilter = .all, query: InboxQuery = InboxQuery(), folds: InboxFolds = InboxFolds(), isFilterOpen: Bool = false) {
        self.filter = filter
        self.query = query
        self.folds = folds
        self.isFilterOpen = isFilterOpen
    }

    /// Takes off the kind and every condition.
    public func clearAll() {
        filter = .all
        query = InboxQuery()
    }
}
