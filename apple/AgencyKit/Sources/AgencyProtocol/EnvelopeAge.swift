import Foundation

/// How old a signed decision may be when the node takes it: `MAX_AGE_SECONDS` of `agency-proto` (docs/protocol.md: "expiry (7 days after it was made …)"). The node refuses an older
/// one, so a device that holds one does not send it: the web and the Android app stop at the same age, and `EnvelopeAgeTests` reads the constant from the node's source.
public enum EnvelopeAge {
    public static let maxSeconds = 7 * 24 * 60 * 60

    /// Whether a decision made at `madeAt` is older than that at `now`, by this device's clock, counted in whole seconds and over the limit as the node counts it by its own: a decision
    /// that is exactly at the limit, or less than a second over, is still sent. The two clocks may differ: one that runs ahead stops a decision the node would still take (the owner
    /// discards it and decides again, and what was written comes back), and one that runs behind sends one the node refuses (which the row then says as a refusal). Both are safe.
    /// A time in the form this app writes (RFC 3339 in UTC, ending in `Z`) that names a date that does not exist, and any time not in that form, is not old: the node reads more forms
    /// than the app writes, and decides. A time ahead of `now` is not old either.
    public static func isPast(madeAt: String, now: Date) -> Bool {
        guard let made = instant(of: madeAt) else { return false }
        return Int(now.timeIntervalSince(made).rounded(.towardZero)) > maxSeconds
    }

    /// The one form of a time on the wire: RFC 3339 in UTC, ending in `Z`, with a date that exists.
    private static func instant(of text: String) -> Date? {
        guard text.range(of: #"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]+)?Z$"#, options: .regularExpression) != nil,
              let date = Timestamp.date(from: text)
        else { return nil }
        // A date that does not exist is rolled to the next (02-30 is 03-02) by some readers: written back, it is not the text it was read from.
        return Timestamp.string(from: date).prefix(19) == text.prefix(19) ? date : nil
    }
}
