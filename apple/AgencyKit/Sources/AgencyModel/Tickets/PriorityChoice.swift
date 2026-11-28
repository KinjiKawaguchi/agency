import AgencyProtocol

/// What the owner picks for a ticket: one of its five priorities, or to clear the one it has. The raw value is the `choice` of the
/// `prioritize` envelope (`DecisionEnvelope.priorityChoices`).
public enum PriorityChoice: String, CaseIterable, Identifiable, Sendable {
    case highest, high, medium, low, deferred
    /// Clears the ticket's own priority, so that it takes its epic's again (`none` in the envelope).
    case clear = "none"

    public var id: String { rawValue }
}
