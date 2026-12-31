import Foundation

extension Ja {
    /// The page of a person or an agent opened from the unit tree: the words are the web's (`i18n/ja/unitPerson.ts`, and `person` of `unitParticipants.ts` for what the head says of
    /// their presence). `PersonPageWordsTieTests` ties each word that is built to the web's and lists the ones that are not built yet.
    public enum UnitPerson {
        public static func back(_ unit: String) -> String { "‹ \(unit)" }
        public static let notFoundTitle = "このメンバーはいません"
        public static let notFoundText = "組織にこのメンバーがいません。"
        public static let kindAgent = "エージェント"
        public static let kindPerson = "人"

        /// What the head says beside the kind: the viewer's turn or waiting on someone else, or the state their team gives (the talk's words).
        public static func word(_ word: MemberPage.Word) -> String {
            switch word {
            case .needsYou: Participants.needsYou
            case .waiting: Participants.waiting
            case .working: Talk.state("working") ?? ""
            case .idle: Talk.state("idle") ?? ""
            case .away: Talk.state("away") ?? ""
            }
        }

        /// The line beside the kind: 「エージェント · 作業中 14:03 から」.
        public static func headLine(kind: String, head: MemberPage.Head?) -> String {
            guard let head else { return kind }
            let since = head.since.map { " \(UnitState.Agents.since(JaFormat.clock($0)))" } ?? ""
            return "\(kind) · \(word(head.word))\(since)"
        }

        /// `held` of the web's `unitPerson`: the tasks a member holds.
        public enum Held {
            public static let title = "抱えているタスク"
            public static let empty = "作業中、リリース待ち、次にやるタスクは、ありません。"
            public static let noProject = "プロジェクトなし"
            public static func backlog(_ count: Int, _ team: String) -> String { "\(team) のバックログで \(count) 件を見る" }
            public static let unnamed = "どのチームにもこのエージェントの名前がないため、タスクを探せません。"
            public static let unnamedMember = "どのチームにもこのメンバーの名前がないため、タスクを探せません。"
            public static func unread(_ teams: [String]) -> String { "\(teams.joined(separator: "、")) を読めませんでした。そこで抱えているものは分かりません。" }
        }

        /// `permissions` of the web's `unitPerson`: what a member may do.
        public enum Permissions {
            public static let title = "権限"
            public static let decides = "決める"
            public static let signs = "署名"
            public static let reads = "読める"
            public static let orgChanges = "組織の変更"
            public static let none = "なし"
            public static let holdsNoKey = "なし（鍵を持たない）"
            public static let ownTeam = "自分のチーム"
            public static let addressedToThem = "自分宛てのリクエスト"
            public static let rootKeyHere = "組織の鍵（このノード）"
            public static func line(_ label: String, _ value: String) -> String { "\(label): \(value)" }
        }

        /// `recent` of the web's `unitPerson`: what moved under the member's name in the last hours.
        public enum Recent {
            public static let title = "最近の動き"
            public static let empty = "直近 6 時間の動きは、ありません。"
            public static let noTeam = "所属するチームの下に、動きを知らせるエージェントのチームがありません。"
            public static func unread(_ teams: [String]) -> String { "\(teams.joined(separator: "、")) を読めませんでした。最近の動きは分かりません。" }
        }

        /// The units a member is in. The title is of `where` of the web's `unitPerson`, what one is there is of its `whoCard`.
        public enum Where {
            public static let title = "所属"
            public static let main = "主務"
            public static let also = "兼務"
            public static let head = "責任者"
        }

        /// `now` of the web's `unitPerson`: what a member is doing now, and for the viewer's own page what waits for their answer.
        public enum Now {
            public static let title = "いまやっていること"
            public static let titleYou = "いまやっていること"
            public static let unreadable = "チームは、状態を知らせていません。"
            public static let human = "メンバーの状態は、チームのランタイムが返すときだけ出ます。"
            public static let teamFailed = "チームを読めませんでした。状態は分かりません。"

            public static func unknown(_ reason: MemberNow.Unknown) -> String {
                switch reason {
                case .teamFailed: teamFailed
                case .unreadable: unreadable
                case .human: human
                }
            }

            public enum Waiting {
                public static let title = "あなた宛てのリクエスト"
                public static let none = "あなたの返事を待っているリクエストは、ありません。"
                public static func some(_ count: Int, _ perTeam: [String]) -> String { "あなたの返事を待っているリクエストが \(count) 件あります（\(perTeam.joined(separator: "、"))）。" }
                public static func team(_ team: String, _ count: Int) -> String { "\(team) \(count) 件" }
                public static let inbox = "インボックスで見る"
                public static let unread = "あなたの返事を待っているリクエストは、まだ読めません。"
                public static func partial(_ perTeam: [String]) -> String { "あなたの返事を待っているリクエスト: \(perTeam.joined(separator: "、"))。" }
                public static func teamsUnread(_ teams: [String]) -> String { "\(teams.joined(separator: "、")) は、まだ読めません。そこで待っているリクエストは分かりません。" }

                /// What the viewer's page says of the requests that wait for their answer, in one or two sentences.
                public static func sentences(_ waiting: WaitingOnYou) -> [String] {
                    guard case .known(let perTeam, let unreadTeams) = waiting else { return [] }
                    let counted = perTeam.map { team($0.team, $0.count) }
                    if !unreadTeams.isEmpty { return perTeam.isEmpty ? [teamsUnread(unreadTeams)] : [partial(counted), teamsUnread(unreadTeams)] }
                    return [waiting.total == 0 ? none : some(waiting.total, counted)]
                }
            }
        }

        /// `person` of the web's `unitParticipants`.
        public enum Participants {
            public static let needsYou = "あなたの返信待ち"
            public static let waiting = "待ち"
            public static func waitingForAnswer(_ title: String) -> String { "あなたの返事を待っています: 「\(title)」" }
            public static func moreRequests(_ count: Int) -> String { "ほか \(count) 件" }
        }
    }
}
