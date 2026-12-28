import Foundation

/// `GET /api/orgs/<org>/progress/projects` (`docs/protocol.md`, "Progress by project"): for each project that moved in the last 24 hours, its progress items in each window and the time of
/// its last one, as the node counted them. The app counts nothing. It is read as the web reads it (`web/src/pages/org-chart/ui/tabs/tasks/progress/projectsProgressAnswers.ts`): an answer that is not
/// what the route promises is a failed read, never a count the app made up.
public struct ProjectsProgress: Decodable, Equatable, Sendable {
    /// The most items a window can hold: ten reads of 500 events, the node's cut.
    public static let mostInAWindow = 5_000
    /// The furthest back a window may reach, in hours.
    static let mostHours = 24 * 7

    public let org: String
    public let generatedAt: Instant
    /// Where each window ends, in hours before `generatedAt`, rising: the first is the last hour, and each starts where the one before it ends.
    public let windowHours: [Int]
    /// Only the projects that had an item in the windows, team by team, each team's most recent first.
    public let projects: [ProjectProgress]
    /// The teams whose activity could not be read: their projects are missing, not still.
    public let unavailable: [TeamUnavailable]
    /// The teams that did more than one read of the node holds: their oldest windows count less than happened.
    public let cut: [String]

    /// How far back the windows reach, in hours: where the last one ends. A decoded answer has at least one window, and the windows rise.
    public let reachHours: Int

    private enum Keys: String, CodingKey { case org, generatedAt, windowHours, projects, unavailable, cut }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        func corrupted(_ key: Keys, _ why: String) -> DecodingError { .dataCorruptedError(forKey: key, in: container, debugDescription: why) }
        org = try container.decode(String.self, forKey: .org)
        generatedAt = try container.decode(Instant.self, forKey: .generatedAt)
        let hours = try container.decode([Int].self, forKey: .windowHours)
        // The windows rise from above 0, and the first is the last hour.
        guard !hours.isEmpty, hours.enumerated().allSatisfy({ $0.element > (hours.indices.contains($0.offset - 1) ? hours[$0.offset - 1] : 0) && $0.element <= Self.mostHours }) else {
            throw corrupted(.windowHours, "the windows do not rise")
        }
        windowHours = hours
        reachHours = hours[hours.count - 1]
        let listed = try container.decode([ProjectProgress].self, forKey: .projects)
        guard listed.allSatisfy({ $0.counts.count == hours.count }) else { throw corrupted(.projects, "a project has no count for a window") }
        guard listed.allSatisfy({ $0.doneCounts.map { $0.count == hours.count } ?? true }) else { throw corrupted(.projects, "a project has no done count for a window") }
        guard Set(listed.map { "\($0.team)/\($0.project)" }).count == listed.count else { throw corrupted(.projects, "a project twice") }
        projects = listed
        unavailable = try container.decode([TeamUnavailable].self, forKey: .unavailable)
        cut = try container.decodeIfPresent([String].self, forKey: .cut) ?? []
        guard cut.allSatisfy({ !$0.isEmpty }) else { throw corrupted(.cut, "a team with no name") }
    }

    public init(org: String, generatedAt: Instant, windowHours: [Int], projects: [ProjectProgress], unavailable: [TeamUnavailable] = [], cut: [String] = []) {
        self.org = org
        self.generatedAt = generatedAt
        self.windowHours = windowHours
        reachHours = windowHours.last ?? 0
        self.projects = projects
        self.unavailable = unavailable
        self.cut = cut
    }
}

/// How far one project moved: its progress items in each window, the most recent window first, the time of its last one, and the tasks that became done.
public struct ProjectProgress: Decodable, Equatable, Sendable {
    /// The org's team id and the epic's reference, which the org's tickets name too.
    public let team: String
    public let project: String
    /// One count for each window, the most recent first.
    public let counts: [Int]
    public let lastAt: Instant
    /// How many of its tasks became done in the 24 hours and are done now; `nil` when the node gave none, which is not 0.
    public let doneIn24Hours: Int?
    /// The same tasks by the window each became done in, one count for each window, the most recent first, adding up to `doneIn24Hours`; `nil` when the node gave none (a node that does not list
    /// `projectDoneWindows`), which is not zeros.
    public let doneCounts: [Int]?

    private enum Keys: String, CodingKey { case team, project, counts, lastAt, doneIn24Hours, doneCounts }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        team = try container.decode(String.self, forKey: .team)
        project = try container.decode(String.self, forKey: .project)
        counts = try container.decode([Int].self, forKey: .counts)
        lastAt = try container.decode(Instant.self, forKey: .lastAt)
        // Left out, never null: a key that is there holds its number or list, and a null is an answer that is not what the route promises.
        doneIn24Hours = container.contains(.doneIn24Hours) ? try container.decode(Int.self, forKey: .doneIn24Hours) : nil
        doneCounts = container.contains(.doneCounts) ? try container.decode([Int].self, forKey: .doneCounts) : nil
        guard !team.isEmpty, !project.isEmpty else { throw DecodingError.dataCorruptedError(forKey: .team, in: container, debugDescription: "no name") }
        // A project is listed because it moved: every count is a count the node can give, and one is not 0.
        guard counts.allSatisfy({ (0...ProjectsProgress.mostInAWindow).contains($0) }), counts.contains(where: { $0 > 0 }) else {
            throw DecodingError.dataCorruptedError(forKey: .counts, in: container, debugDescription: "not the counts of a project that moved")
        }
        // The tasks done are counts the node can give too, and the ones by window add up to the ones of the day when the node gave both.
        func isCount(_ number: Int) -> Bool { (0...ProjectsProgress.mostInAWindow).contains(number) }
        guard doneIn24Hours.map(isCount) ?? true, doneCounts?.allSatisfy(isCount) ?? true else {
            throw DecodingError.dataCorruptedError(forKey: .doneCounts, in: container, debugDescription: "not the counts of tasks done")
        }
        if let doneIn24Hours, let doneCounts, WireNumber.sum(doneCounts) != doneIn24Hours {
            throw DecodingError.dataCorruptedError(forKey: .doneCounts, in: container, debugDescription: "the tasks done by window do not add up to the tasks done in the day")
        }
    }

    public init(team: String, project: String, counts: [Int], lastAt: Instant, doneIn24Hours: Int? = nil, doneCounts: [Int]? = nil) {
        self.team = team
        self.project = project
        self.counts = counts
        self.lastAt = lastAt
        self.doneIn24Hours = doneIn24Hours
        self.doneCounts = doneCounts
    }
}
