import Foundation

/// How a banner follows a finger that drags it, and when the drag closes the banners: an upward drag moves the banner with the finger and closes
/// them once its projected end is far enough up; a downward drag is pulled back, so the banner cannot be dragged away from the edge it hangs from.
public enum NewsBannerSwipe {
    /// How far up the drag is projected to end for the banners to close, in points.
    public static let dismissDistance = 60.0
    /// The most a banner can be pulled down, in points.
    public static let resistance = 40.0

    /// Where the banner is for a drag of `translation` points (negative is up): with the finger upward, and held back downward.
    public static func offset(for translation: Double) -> Double {
        translation <= 0 ? translation : resistance * (1 - 1 / (translation / resistance + 1))
    }

    /// Whether a drag that is projected to end `projectedEnd` points from where it started (negative is up) closes the banners.
    public static func dismisses(projectedEnd: Double) -> Bool {
        projectedEnd <= -dismissDistance
    }
}
