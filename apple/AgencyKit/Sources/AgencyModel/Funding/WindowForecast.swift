import AgencyAPI
import Foundation

public enum WindowStatus: Equatable, Sendable {
    /// The node says the window will go partly unused.
    case waste
    case ok
    /// The node says the limit is reached before the reset.
    case overrun

    /// The node's word for it; `nil` for one this app does not know, which is no verdict.
    init?(_ status: UsageForecast.Status) {
        switch status {
        case .unused: self = .waste
        case .onPace: self = .ok
        case .willRunOut: self = .overrun
        case .unknown: return nil
        }
    }
}

/// A usage window as the node says it is going: the projection, when it is full, whether there is a pace and the status are the node's (`UsageWindow.forecast`). The app holds no cut and
/// works out none of them.
public struct WindowForecast: Equatable, Sendable {
    public let utilization: Int
    public let resetsAt: Date
    /// Percent the node expects at the reset.
    public let projectedAtReset: Double
    /// When the limit is reached, if the node says that happens before the reset.
    public let hitAt: Date?
    public let status: WindowStatus
    /// Whether the projection comes from a pace; `nil` when the node does not say.
    public let hasPace: Bool?
    private let lengthSeconds: TimeInterval
    private let secondsLeft: TimeInterval

    /// The window as the node's forecast says it. `nil` when the node gave none (an earlier release, or a reading it could not forecast), when its status is one this app does not know, and
    /// when the reset has already passed, which means the reading is out of date and says nothing about the current window.
    public init?(reading: UsageWindow, now: Date) {
        let resetsAt = reading.resetsAt.date
        guard let forecast = reading.forecast, let status = WindowStatus(forecast.status), resetsAt.timeIntervalSince(now) > 0 else { return nil }
        utilization = reading.utilization
        self.resetsAt = resetsAt
        projectedAtReset = Double(forecast.projectedAtReset)
        hitAt = forecast.fullAt?.date
        hasPace = forecast.hasPace
        self.status = status
        lengthSeconds = TimeInterval(reading.lengthHours) * 3600
        secondsLeft = resetsAt.timeIntervalSince(now)
    }

    /// When the pace so far reaches `percent` of the window, if that comes before the reset: `nil` when it is already reached, when the node does not say there is a pace, and when the
    /// projection the node gave stops short of it.
    public func reaches(percent: Double) -> Date? {
        guard hasPace == true, Double(utilization) < percent, projectedAtReset >= percent else { return nil }
        let elapsed = min(lengthSeconds, max(0, lengthSeconds - secondsLeft))
        return resetsAt.addingTimeInterval(-lengthSeconds + elapsed * percent / Double(utilization))
    }
}
