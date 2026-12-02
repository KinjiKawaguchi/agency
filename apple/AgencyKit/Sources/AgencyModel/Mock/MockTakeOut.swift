import Foundation

/// The take-out of a mock's page (`docs/protocol.md`, "What the client takes out first"): each pass parses the page into a document, removes what loads, navigates, submits or runs,
/// puts the policy first in its `head`, and writes the document out; the pass is run again on what it wrote until a pass takes nothing out (at most three passes), because a page that is written out
/// and read again need not be the same document. The pass itself is the platform's parser's (a web view's `DOMParser`); this is what decides what is drawn from it.
public enum MockTakeOut {
    /// The page to draw, or `nil` when it must not be drawn: a pass failed, the passes did not reach a page they leave as it is within `MockSandbox.maxPasses`, or the time was
    /// up. The frame then says the fallback and never the page it was given.
    public static func run(
        _ page: String, timeout: Duration = MockSandbox.takeOutTimeout, pass: @escaping @Sendable (String) async throws -> String
    ) async -> String? {
        await withTaskGroup(of: String?.self) { group in
            group.addTask { await fixedPoint(of: page, pass: pass) }
            group.addTask {
                try? await Task.sleep(for: timeout)
                return nil
            }
            // The first to answer decides; a late answer of the other is dropped.
            let first = await group.next() ?? nil
            group.cancelAll()
            return first
        }
    }

    static func fixedPoint(of page: String, pass: @Sendable (String) async throws -> String) async -> String? {
        var current = page
        for _ in 0..<MockSandbox.maxPasses {
            if Task.isCancelled { return nil }
            guard let next = try? await pass(current) else { return nil }
            if next == current { return current }
            current = next
        }
        return nil
    }
}
