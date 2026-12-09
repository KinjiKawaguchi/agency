import AgencyProtocol
import Foundation

extension NodeClient {
    /// The plugins this node can run, on or off, in the node's order. The owner's alone (403 for anyone else); a node that does not list `plugins` answers 404, so it is not asked.
    public func plugins() async throws -> PluginList {
        try await get("/api/plugins")
    }

    /// Turns a plugin on or off (`POST /api/plugins/<plugin>/on` or `/off`, no body) and answers it as it is then, also when it was so already. 404 for one that is no longer available. The
    /// owner's alone.
    public func switchPlugin(plugin: String, isOn: Bool) async throws -> PluginEntry {
        let path = "/api/plugins/\(Self.segment(plugin))/\(isOn ? "on" : "off")"
        let answer: PluginEntry = try await write("POST", path, body: nil)
        guard answer.id == plugin else { throw NodeError.unreadable("another plugin") }
        return answer
    }

    /// The org's attachments, each with its panel's state, how many rules are broken and unknown, and `marked`, by which alone the org tree marks a unit. The owner's alone; 404 for an
    /// org not written in units.
    public func orgPlugins(org: String) async throws -> OrgPlugins {
        let answer: OrgPlugins = try await get("/api/orgs/\(Self.segment(org))/plugins")
        guard answer.org == org else { throw NodeError.unreadable("the plugins of another org") }
        return answer
    }

    /// The panels of a unit in the language of this app's screens, which is Japanese: see `unitPlugins(org:unit:language:)`.
    public func unitPlugins(org: String, unit: String) async throws -> UnitPlugins {
        try await unitPlugins(org: org, unit: unit, language: .japanese)
    }

    /// The panels of a unit: one for each plugin that is on and attached to it or to a unit above it, nearest first. The owner's alone; 404 for an org not written in units or a unit its
    /// definition does not name. `lang` says the language of the viewer, so that the parts of a plugin built into the node come in it; a node that does not know it answers English, and
    /// no other plugin read takes it (the list of the org's attachments carries no parts).
    public func unitPlugins(org: String, unit: String, language: PanelLanguage) async throws -> UnitPlugins {
        let answer: UnitPlugins = try await get("/api/orgs/\(Self.segment(org))/units/\(Self.segment(unit))/plugins?lang=\(language.rawValue)")
        guard answer.org == org, answer.unit == unit else { throw NodeError.unreadable("the plugins of another unit") }
        return answer
    }

    /// Attaches a plugin to a unit, or replaces its attachment in the same write, and answers the attachment as the node keeps it. A plugin that has keys takes no settings (400).
    public func attachPlugin(org: String, unit: String, plugin: String, input: PluginAttachInput) async throws -> PluginAttachment {
        let body = Data(try CanonicalJSON.encode(input.json).utf8)
        let answer: PluginAttachment = try await write("PUT", Self.pluginPath(org: org, unit: unit, plugin: plugin), body: body)
        guard answer.org == org, answer.unit == unit, answer.plugin == plugin else { throw NodeError.unreadable("the attachment of another plugin") }
        return answer
    }

    /// Detaches a plugin from a unit: the node answers 204, also when it was not attached.
    public func detachPlugin(org: String, unit: String, plugin: String) async throws {
        _ = try await writeResponse("DELETE", Self.pluginPath(org: org, unit: unit, plugin: plugin), body: nil)
    }

    private static func pluginPath(org: String, unit: String, plugin: String) -> String {
        "/api/orgs/\(segment(org))/units/\(segment(unit))/plugins/\(segment(plugin))"
    }
}
