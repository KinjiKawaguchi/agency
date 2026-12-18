/// Whether the composer's field gets the keyboard back once a message is signed. The field waits while a message is signed (words typed meanwhile would be
/// cleared with the signed ones), and a field that waits gives up its focus: the keyboard would go down on each send, and the owner would tap the field again
/// for the next line. The field had the keyboard when the send was pressed, so it has it again when the signing ends, whether the message was kept, refused
/// or the confirmation was cancelled: the words, or the next line, are written in the same place.
public struct ComposerFocus: Equatable, Sendable {
    /// The field had the keyboard when the send was pressed, and the signing has not ended yet.
    public let returnsAfterSigning: Bool

    public init(returnsAfterSigning: Bool = false) {
        self.returnsAfterSigning = returnsAfterSigning
    }

    /// The send was pressed: what is kept is whether the field had the keyboard then.
    public static func sending(fieldFocused: Bool) -> ComposerFocus {
        ComposerFocus(returnsAfterSigning: fieldFocused)
    }

    /// Whether the field takes the keyboard back now that the signing is or is not under way: only once it ends, and only when the field had it.
    public func refocuses(isSigning: Bool) -> Bool {
        !isSigning && returnsAfterSigning
    }

    /// What is kept after the signing is or is not under way: once it ends, nothing is waited for.
    public func after(isSigning: Bool) -> ComposerFocus {
        isSigning ? self : ComposerFocus()
    }
}
