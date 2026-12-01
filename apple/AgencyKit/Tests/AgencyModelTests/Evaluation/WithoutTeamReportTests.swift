@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("What the evaluation says of the pull requests without a team")
struct WithoutTeamReportTests {
    @Test("the org's: each repository with how many merged, by type, and the reverts, then the total, in the web's words")
    func rows() throws {
        let sample = try TeamEvaluationReportTests.sample()
        let report = WithoutTeamReport(try #require(sample.withoutTeam))
        #expect(report.rows.map(\.repo) == ["acme/app", "acme/web"])
        #expect(report.rows[0] == WithoutTeamReport.Row(repo: "acme/app", merged: "2", byType: "修正 1 · 雑務 1", reverts: "0"))
        #expect(report.rows[1] == WithoutTeamReport.Row(repo: "acme/web", merged: "1", byType: "ドキュメント 1", reverts: "1"))
        #expect(report.total == WithoutTeamReport.Row(repo: "すべてのリポジトリ", merged: "3", byType: "修正 1 · ドキュメント 1 · 雑務 1", reverts: "1"))
    }

    @Test("a team that lists some says how many merged in its repositories with no team, reverts included; one that lists none says nothing")
    func teamNote() throws {
        let sample = try TeamEvaluationReportTests.sample()
        let app = try #require(sample.teams.first { $0.team == "app" })
        let docs = try #require(sample.teams.first { $0.team == "docs" })
        #expect(TeamEvaluationReport(numbers: app, label: "App", days: 14).withoutTeamNote == Ja.Evaluation.WithoutTeam.inTeam(4))
        #expect(TeamEvaluationReport(numbers: docs, label: "Docs", days: 14).withoutTeamNote == nil)
        #expect(WithoutTeamReport.note([WithoutTeamRepository(repo: "acme/app", merged: MergedCounts(), reverts: 0)]) == nil, "none merged is nothing to say")
    }

    @Test("the words are the web's, letter for letter (web/src/i18n/ja/evaluation.ts, withoutTeam)")
    func words() {
        typealias Words = Ja.Evaluation.WithoutTeam
        #expect(Words.title == "チームのないプルリクエスト")
        #expect(Words.lead == "複数のチームが共有するリポジトリにマージされたプルリクエストのうち、閉じたイシューにチームの欄の値がない件と、イシューを閉じていない件です。どのチームの数字にも入らず、ここで 1 件ずつ数えます。イシューを作るときにチームの欄を設定してください。")
        #expect(Words.repository == "リポジトリ")
        #expect(Words.merged == "マージ")
        #expect(Words.byType == "種類別")
        #expect(Words.reverts == "リバート")
        #expect(Words.total == "すべてのリポジトリ")
        #expect(Words.inTeam(4) == "このチームのリポジトリには、ほかにチームのないマージが 4 件あります。この数字には入っておらず、下の組織の一覧で 1 件ずつ数えています。")
    }

    /// The `withoutTeam` block of the web's Japanese evaluation words (`web/src/i18n/ja/evaluation.ts`), as written.
    private static func webBlock(from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("web/src/i18n/ja/evaluation.ts"), encoding: .utf8)
        guard let start = text.range(of: "  withoutTeam: {"), let end = text.range(of: "\n  },", range: start.upperBound..<text.endIndex) else { return "" }
        return String(text[start.upperBound..<end.lowerBound])
    }

    /// The text of `key: '…'` in `block`, or of `key: (count) => ` + "`…`" with `${count}` as `count`.
    private static func word(_ key: String, in block: String, count: Int = 4) -> String? {
        for line in block.split(separator: "\n") {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            if trimmed.hasPrefix("\(key): '"), trimmed.hasSuffix("',") {
                return String(trimmed.dropFirst(key.count + 3).dropLast(2))
            }
            if trimmed.hasPrefix("\(key): (count) => `"), trimmed.hasSuffix("`,") {
                let template = trimmed.dropFirst("\(key): (count) => `".count).dropLast(2)
                return template.replacingOccurrences(of: "${count}", with: String(count))
            }
        }
        return nil
    }

    @Test("the apps say what the web says: each word is read from the web's file, so a change on either side fails here")
    func sameWordsAsTheWeb() throws {
        let block = try Self.webBlock()
        typealias Words = Ja.Evaluation.WithoutTeam
        let pairs: [(String, String)] = [
            ("title", Words.title), ("lead", Words.lead), ("repository", Words.repository), ("merged", Words.merged),
            ("byType", Words.byType), ("reverts", Words.reverts), ("total", Words.total), ("inTeam", Words.inTeam(4)),
        ]
        #expect(!block.isEmpty, "the web's file has a withoutTeam block")
        for (key, apps) in pairs {
            #expect(Self.word(key, in: block) == apps, "\(key): the web says \(Self.word(key, in: block) ?? "nothing"), the apps \(apps)")
        }
    }
}
