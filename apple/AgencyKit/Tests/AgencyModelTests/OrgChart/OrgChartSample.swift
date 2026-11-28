import AgencyAPI
import Foundation

/// The node's own sample of the org chart answer (`testdata/orgchart.sample.json`), the one the Rust tests, the web client and these tests share.
enum OrgChartSample {
    static func answer(from file: String = #filePath) throws -> OrgChartAnswer {
        // Tests/AgencyModelTests/OrgChart/OrgChartSample.swift: six levels up is the repository root.
        var url = URL(fileURLWithPath: file)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let data = try Data(contentsOf: url.appendingPathComponent("testdata/orgchart.sample.json"))
        return try JSONDecoder().decode(OrgChartAnswer.self, from: data)
    }

    /// The sample as a node that says its org is written in units answers it.
    static func inUnits() throws -> OrgChartAnswer {
        let sample = try answer()
        return OrgChartAnswer(
            org: sample.org, label: sample.label, version: sample.version, head: sample.head, units: sample.units, members: sample.members,
            shape: ChartShape.units
        )
    }
}
