@testable import AgencyModel
import Testing

/// The composer's field waits while a message is signed, which takes its keyboard: the field that had it when the send was pressed gets it back once the
/// signing ends, so that the next line is written without a tap.
@Suite("The composer keeps the keyboard across a send")
struct ComposerFocusTests {
    @Test("a field that had the keyboard when the send was pressed gets it back when the signing ends, not before")
    func returnsAfterSigning() {
        let pressed = ComposerFocus.sending(fieldFocused: true)
        #expect(!pressed.refocuses(isSigning: true), "not while the words are signed: the field waits")
        let signing = pressed.after(isSigning: true)
        #expect(signing == pressed, "what the field had is kept while the signing goes on")
        #expect(signing.refocuses(isSigning: false), "the keyboard comes back once the signing ends")
    }

    @Test("a field that did not have the keyboard is not given it: a send with the button alone leaves the keyboard down")
    func notFocusedStaysDown() {
        let pressed = ComposerFocus.sending(fieldFocused: false)
        #expect(!pressed.refocuses(isSigning: false) && !pressed.after(isSigning: true).refocuses(isSigning: false))
    }

    @Test("the keyboard comes back once: after the signing ends, a later end of a signing the field was not focused for does not give it again")
    func onlyOnce() {
        let ended = ComposerFocus.sending(fieldFocused: true).after(isSigning: true).after(isSigning: false)
        #expect(ended == ComposerFocus() && !ended.refocuses(isSigning: false))
        #expect(!ComposerFocus().refocuses(isSigning: false), "nothing pressed, nothing given")
    }
}
