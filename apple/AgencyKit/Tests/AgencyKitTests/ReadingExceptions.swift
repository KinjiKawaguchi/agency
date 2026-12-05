/// The stores that still describe a read with their own `Loading` enum or `hasAnswered` flag, each with the day it has to be moved by and the issue that moves
/// it. `ReadingGuardTests` fails on a store that is not here, on an entry whose store has moved (delete the line in the pull request that moves it), and on
/// an entry past its day. The day is the same for all of them so that none is left for last.
enum ReadingExceptions {
    struct Entry {
        /// The file, from `apple/`.
        let file: String
        /// The last day the store may still describe its read in its own way (`yyyy-MM-dd`).
        let until: String
        let issue: String
        let why: String
    }

    private static let expiry = "2026-12-31"
    private static let why = "describes its read with its own loading state; moves to Reading"

    static let all: [Entry] = [
        Entry(file: "AgencyKit/Sources/AgencyModel/Metrics/NodeSpeedStore.swift", until: expiry, issue: "#2056", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/Tickets/TicketsStore.swift", until: expiry, issue: "#2057", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/Desk/DeskStore.swift", until: expiry, issue: "#2058", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/Outcomes/OutcomesStore.swift", until: expiry, issue: "#2059", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/People/PeopleStore.swift", until: expiry, issue: "#2060", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/Evaluation/EvaluationStore.swift", until: expiry, issue: "#2061", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/Overview/OverviewStore.swift", until: expiry, issue: "#2062", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/Costs/CostsStore.swift", until: expiry, issue: "#2063", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/OrgChart/OrgChartStore.swift", until: expiry, issue: "#2064", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/Talk/ConversationStore.swift", until: expiry, issue: "#2065", why: why),
        Entry(file: "AgencyKit/Sources/AgencyModel/Talk/TalkStore.swift", until: expiry, issue: "#2066", why: why),
    ]
}
