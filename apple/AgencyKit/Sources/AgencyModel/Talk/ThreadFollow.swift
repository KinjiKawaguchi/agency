/// How the thread moves when a new entry comes last: the reader keeps where they are. A new entry is followed only when the end is already on the screen,
/// or when the owner wrote it. The first fill goes to the newest entry; it and Reduce Motion move without animation.
public enum ThreadFollow: Equatable, Sendable {
    /// The position stays where the reader has it.
    case stay
    /// To the new entry at once.
    case jump
    /// To the new entry with an animation.
    case glide

    /// - Parameters:
    ///   - previousLast: the id of the entry that was last before, `nil` while the thread had none (the first fill).
    ///   - newLast: the entry that is last now.
    ///   - isEndOnScreen: whether the end of the thread was on the screen before the new entry came.
    ///   - reducesMotion: whether the person asked for less motion.
    public static func after(previousLast: String?, newLast: ThreadEntry?, isEndOnScreen: Bool, reducesMotion: Bool) -> ThreadFollow {
        guard let newLast else { return .stay }
        // A chat opens at its newest entry, wherever the empty list stood.
        if previousLast == nil { return .jump }
        guard isEndOnScreen || newLast.isOwners else { return .stay }
        return reducesMotion ? .jump : .glide
    }
}
