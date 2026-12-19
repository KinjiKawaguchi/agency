/// Which entries of a conversation have just come: the ones after the entry that was last before. The first fill of a thread (nothing was last before), a change
/// that only unfolds earlier entries above the ones shown, and an entry that vanished and took the old last one with it are not arrivals.
public enum ThreadArrival {
    /// - Parameters:
    ///   - previous: the ids of the entries shown before, oldest first.
    ///   - current: the ids shown now.
    /// - Returns: the ids of the entries that stand after the one that was last before.
    public static func ids(from previous: [String], to current: [String]) -> Set<String> {
        guard let last = previous.last, let position = current.lastIndex(of: last) else { return [] }
        return Set(current[(position + 1)...])
    }
}
