import Testing

@testable import AgencyModel

@Suite("When the app makes a haptic")
struct HapticMomentTests {
    @Test("a choice is a selection only when there is a new one: not when it is taken away, not when it stays")
    func picked() {
        #expect(HapticMoment.picked(from: nil, to: "a") == .selection)
        #expect(HapticMoment.picked(from: "a", to: "b") == .selection)
        #expect(HapticMoment.picked(from: "a", to: nil) == nil)
        #expect(HapticMoment.picked(from: "a", to: "a") == nil)
        #expect(HapticMoment.picked(from: nil, to: nil) == nil)
    }

    @Test("a failure is an error when it is new, and not when it goes away or is the same")
    func failure() {
        #expect(HapticMoment.failureAppeared(from: nil, to: "no") == .error)
        #expect(HapticMoment.failureAppeared(from: "no", to: "again") == .error)
        #expect(HapticMoment.failureAppeared(from: "no", to: nil) == nil)
        #expect(HapticMoment.failureAppeared(from: "no", to: "no") == nil)
    }

    @Test("a commit is a success when it becomes so, and not when it stays or ends")
    func commit() {
        #expect(HapticMoment.becameTrue(from: false, to: true) == .success)
        #expect(HapticMoment.becameTrue(from: true, to: true) == nil)
        #expect(HapticMoment.becameTrue(from: true, to: false) == nil)
        #expect(HapticMoment.becameTrue(from: false, to: false) == nil)
    }

    @Test("listening starts and stops, and nothing is felt when it stays")
    func listening() {
        #expect(HapticMoment.listening(from: false, to: true) == .start)
        #expect(HapticMoment.listening(from: true, to: false) == .stop)
        #expect(HapticMoment.listening(from: true, to: true) == nil)
        #expect(HapticMoment.listening(from: false, to: false) == nil)
    }

    @Test("what was under way ends in a success, or an error when what ended has a failure; a start, no change or an unknown state is nothing")
    func ending() {
        #expect(HapticMoment.ending(from: ["a"], to: [], failures: [:]) == .success)
        #expect(HapticMoment.ending(from: ["a"], to: [], failures: ["a": "no"]) == .error)
        #expect(HapticMoment.ending(from: ["a", "b"], to: ["b"], failures: ["b": "no"]) == .success, "a failure of one that is still under way is not of the one that ended")
        #expect(HapticMoment.ending(from: ["a", "b"], to: [], failures: ["b": "no"]) == .error)
        #expect(HapticMoment.ending(from: [], to: ["a"], failures: [:]) == nil)
        #expect(HapticMoment.ending(from: ["a"], to: ["a"], failures: [:]) == nil)
        #expect(HapticMoment.ending(from: nil, to: [], failures: [:]) == nil)
        #expect(HapticMoment.ending(from: ["a"], to: nil, failures: [:]) == nil)
    }

    @Test("this phone being added is a success only after it asked and waited, not when the first reading finds it added")
    func phoneAdded() {
        let waiting = PairingStore.Status.waiting(code: "1234", approval: .atTheNode(command: "agency device-add"))
        #expect(HapticMoment.phoneAdded(from: waiting, to: .ready(orgs: ["acme"])) == .success)
        #expect(HapticMoment.phoneAdded(from: .checking, to: .ready(orgs: ["acme"])) == nil)
        #expect(HapticMoment.phoneAdded(from: .notRequested, to: .ready(orgs: ["acme"])) == nil)
        #expect(HapticMoment.phoneAdded(from: .ready(orgs: ["acme"]), to: .ready(orgs: ["acme", "b"])) == nil)
        #expect(HapticMoment.phoneAdded(from: waiting, to: .failed("no")) == nil)
        #expect(HapticMoment.phoneAdded(from: nil, to: .ready(orgs: [])) == nil)
    }
}
