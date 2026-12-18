import Foundation

/// The keys of the inbox for a hardware keyboard (iPad, Mac): 1 to 9 pick the option at that place, j and k move to the next and the previous request of the list as it is
/// drawn, and Escape closes the request that is open. What a key does is decided here; the screen only binds the keys and does not bind them while a text field has the focus.
public enum DeskKeys {
    /// The most options a key picks: 1 to 9.
    public static let pickable = 9

    /// The key that picks the option at `index` (counted from 0), or `nil` for the tenth and after.
    public static func pickKey(at index: Int) -> Character? {
        (0..<pickable).contains(index) ? Character(String(index + 1)) : nil
    }

    /// The request a step from `id` reaches in the list's order. It stays where it is at either end (nothing is wrapped round to the other end), and with no request open, a step
    /// forward opens the first and a step back the last.
    public static func neighbour(of id: String?, step: Int, in ids: [String]) -> String? {
        guard !ids.isEmpty, step != 0 else { return nil }
        guard let id, let position = ids.firstIndex(of: id) else { return step > 0 ? ids.first : ids.last }
        let target = position + step
        return ids.indices.contains(target) ? ids[target] : nil
    }
}

extension InboxList {
    /// The requests in the order they are drawn, without those of a group that is folded.
    public func shownItemIDs(folds: InboxFolds) -> [String] {
        sections.filter { !folds.isFolded($0.key, isSearching: query.isSearching) }.flatMap { $0.items.map(\.id) }
    }
}
