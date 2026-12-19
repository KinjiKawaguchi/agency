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

    /// Whether a box to decide binds its options' keys. The box is drawn again in the sheet the bar opens, over the page's own, and a key must pick in one box only, the one the owner
    /// is looking at: the page's box binds none while the sheet is up, and none binds while a text field has the focus.
    public static func bindsOptionKeys(isTyping: Bool, isBehindSheet: Bool) -> Bool { !isTyping && !isBehindSheet }

    /// Whether a box to decide binds ⌘ Return to the button it sends with. With the box drawn on the page and in the sheet, the page's binds it only while no sheet is up, so that one
    /// press sends from one box. It is bound while a text field has the focus, because the note is where it is meant to be pressed.
    public static func bindsSendKey(isBehindSheet: Bool) -> Bool { !isBehindSheet }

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
