import Foundation

/// Hands a tapped notification to the app, and tells the system when that is done.
///
/// The system's handler for a tap (`userNotificationCenter(_:didReceive:withCompletionHandler:)`) makes UIKit save the state of the app when it is called, and UIKit
/// asserts that this happens on the main thread. A delegate method that is `async` has the handler called by the compiler's thunk after the method returns, on whatever
/// executor the method ended on, which for a `nonisolated` method is a pool thread: the app aborted at that call on every tap. So the delegate takes the handler as
/// it is, and this puts both what the tap opens and the handler's call on the main actor, in that order, whatever thread the system called from.
public enum NotificationTapDelivery {
    /// Runs `open` with the tap, then `finish`, both on the main actor. The task it returns ends when `finish` has returned.
    @discardableResult
    public static func deliver(
        _ tap: NotificationTap, open: @escaping @MainActor (NotificationTap) -> Void, finish: @escaping @MainActor () -> Void
    ) -> Task<Void, Never> {
        Task { @MainActor in
            open(tap)
            finish()
        }
    }
}
