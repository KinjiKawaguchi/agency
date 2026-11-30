import Foundation
import Testing

/// How often `waitUntil` asks, which does not depend on the machine: a condition that holds is not waited on for the limit.
@MainActor
@Suite("waitUntil asks until the condition holds")
struct WaitUntilQuestionsTests {
    @Test("a condition that holds on its third question is asked three times in the wait and once at the end, and the wait does not run on to its limit")
    func countsTheQuestions() async {
        var asked = 0
        await waitUntil {
            asked += 1
            return asked >= 3
        }
        #expect(asked == 4)
    }

    private actor Questions {
        private(set) var asked = 0
        func ask() -> Int {
            asked += 1
            return asked
        }
    }

    @Test("the same for a condition that is asked with await: three questions in the wait, one at the end, and no wait for the limit")
    func countsTheAwaitedQuestions() async {
        let questions = Questions()
        await waitUntil { await questions.ask() >= 3 }
        #expect(await questions.asked == 4)
    }
}
