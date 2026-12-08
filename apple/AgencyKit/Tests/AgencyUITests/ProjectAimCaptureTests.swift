#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
@testable import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The aim line of a project's detail drawn from made-up data, offscreen and never in an app: the aims with and without a target and one of a KPI no read lists, no aim, a read that failed and a
/// read that is awaited. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks say that the detail is drawn.
@MainActor
@Suite("The aim of a project, rendered", .serialized)
struct ProjectAimCaptureTests {
    private final class Source: ProjectAimsSource, @unchecked Sendable {
        let result: Result<OrgDefinition, Error>
        init(_ result: Result<OrgDefinition, Error>) { self.result = result }
        func orgDefinition(org: String) async throws -> OrgDefinition { try result.get() }
    }

    private static let kpis = [
        #"{"id":"activation","label":"Activation","kind":"product","unit":"percent","goodWhen":"higher"}"#,
        #"{"id":"signups","label":"Sign-ups","kind":"product","unit":"count","goodWhen":"higher"}"#,
    ]

    private static func definition(aimed: [String]) -> OrgDefinition {
        let aims = aimed.map { #"{"epic":"app#1","kpi":"\#($0)"}"# }.joined(separator: ",")
        let json = #"{"org":"acme","label":"Acme","departments":[],"people":[],"teams":[{"id":"app","label":"App","department":null,"node":"http://n","plan":{"allocation":{},"weeklyBudgetUsd":0,"aims":[\#(aims)]}}],"kpis":[\#(kpis.joined(separator: ","))]}"#
        return try! JSONDecoder().decode(OrgDefinition.self, from: Data(json.utf8))
    }

    private static let chart: OrgChartAnswer = {
        let unit = #"{"id":"app","label":"App","holds":{"people":0,"agents":0},"targets":[{"kpi":"activation","value":"41.5","by":"2027-03-31"}]}"#
        let json = #"{"org":"acme","label":"Acme","version":3,"units":[\#(unit)],"members":[],"shape":2,"kpis":[\#(kpis[0])]}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }()

    private static func detail(_ result: Result<OrgDefinition, Error>) async -> some View {
        let store = ProjectAimsStore(source: Source(result))
        await store.refresh(org: "acme")
        let project = ProjectDetailCaptureTests.project
        return ProjectDetailView(
            project: project, tasks: ProjectDetailCaptureTests.tasks(of: project), teamName: "App", teamNameOf: nil, unanswered: nil, aim: AimSource(org: "acme", chart: chart, store: store, isTeamsPage: true), onBack: {}
        )
    }

    @Test("the aims with a target, with none and of an unknown KPI: a phone's width and a Mac window's, light and dark")
    func aims() async {
        let view = await Self.detail(.success(Self.definition(aimed: ["activation", "signups", "churn"])))
        let schemes: [ColorScheme] = Snapshot.outputDirectory == nil ? [.light] : [.light, .dark]
        for scheme in schemes {
            for (name, width) in [("phone", CGFloat(390)), ("mac", CGFloat(1100))] {
                #expect(ProjectDetailCaptureTests.draw(view, width: width, scheme: scheme, name: "aim-\(name)").pixelsWide > 0)
            }
        }
    }

    @Test("no aim, a read that failed and a read that is awaited")
    func states() async {
        let none = await Self.detail(.success(Self.definition(aimed: [])))
        let failed = await Self.detail(.failure(NodeError.http(status: 500, message: "The node could not answer.")))
        let waiting = await Self.detail(.failure(CancellationError()))
        #expect(ProjectDetailCaptureTests.draw(none, width: 390, scheme: .light, name: "aim-none").pixelsWide > 0)
        #expect(ProjectDetailCaptureTests.draw(failed, width: 390, scheme: .light, name: "aim-failed").pixelsWide > 0)
        #expect(ProjectDetailCaptureTests.draw(waiting, width: 390, scheme: .light, name: "aim-loading").pixelsWide > 0)
    }
}
#endif
