#if canImport(WebKit) && canImport(Network)
import Foundation

/// The one place that says whether a page may run its scripts: only when the content blocker list compiled, the page's store has the hole's proxy with no failover, the app still holds the hole's port, the
/// relay's two files are in the bundle and the system is at least the floor of every API the walls use. With any of the five missing there is no session, and the page is drawn as it is without scripts.
struct PageScriptGate: Equatable {
    let rulesAreCompiled: Bool
    let proxyIsSet: Bool
    let holeIsListening: Bool
    let relayFilesArePresent: Bool
    let systemIsAtFloor: Bool

    var allowsScripts: Bool { rulesAreCompiled && proxyIsSet && holeIsListening && relayFilesArePresent && systemIsAtFloor }

    /// The lowest system each wall's API needs: the proxy of a data store, the scheme handler and the content blocker lists.
    static let floor: OperatingSystemVersion = {
        #if os(iOS)
        OperatingSystemVersion(majorVersion: 17, minorVersion: 4, patchVersion: 0)
        #else
        OperatingSystemVersion(majorVersion: 14, minorVersion: 0, patchVersion: 0)
        #endif
    }()

    static var runningSystemIsAtFloor: Bool { ProcessInfo.processInfo.isOperatingSystemAtLeast(floor) }
}
#endif
