import Foundation

/// The kinds of haptic the app makes. The screens map them to the system's.
public enum HapticKind: Sendable, Equatable {
    case selection, success, error, start, stop
}

/// When the app makes a haptic: only at the moment of a commit, an error or a choice, and only when the state that the screen draws changes, never for a press alone and never for
/// what was already so when the screen came up. Each function takes the state before and after, as the screens' `sensoryFeedback` hands them over, and says the haptic or `nil`.
public enum HapticMoment {
    /// An option is chosen: there is one now that was not the one before.
    public static func picked(from old: String?, to new: String?) -> HapticKind? {
        new != nil && new != old ? .selection : nil
    }

    /// A failure is said now that was not said before.
    public static func failureAppeared(from old: String?, to new: String?) -> HapticKind? {
        new != nil && new != old ? .error : nil
    }

    /// Something that was not so now is, and it is a commit.
    public static func becameTrue(from old: Bool, to new: Bool) -> HapticKind? {
        new && !old ? .success : nil
    }

    /// The microphone starts or stops listening.
    public static func listening(from old: Bool, to new: Bool) -> HapticKind? {
        guard old != new else { return nil }
        return new ? .start : .stop
    }

    /// Something that was under way, by id, has ended: an error when any of those that ended has a failure, otherwise a success. Nothing when none ended, or when what was under way is not known.
    public static func ending(from old: Set<String>?, to new: Set<String>?, failures: [String: String]) -> HapticKind? {
        guard let old, let new else { return nil }
        let ended = old.subtracting(new)
        guard !ended.isEmpty else { return nil }
        return ended.contains { failures[$0] != nil } ? .error : .success
    }

    /// This phone was added while its screen waited for it: from asking to being added, and not from a first reading that finds it added.
    public static func phoneAdded(from old: PairingStore.Status?, to new: PairingStore.Status?) -> HapticKind? {
        guard case .waiting = old, case .ready = new else { return nil }
        return .success
    }
}
