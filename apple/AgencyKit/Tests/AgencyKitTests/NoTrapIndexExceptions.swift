import Foundation

/// The reads of an array by a number in the code (`x[0]`, `x[1...3]`, `x[..<4]`, `x[list.count - 1]`) that the scan of `NoTrapGuardTests` finds, each with where the size is checked: a
/// read past the end of an array ends the app, and the scan cannot tell a checked read from an unchecked one, so a new read has to say where its size is checked, here, or use what
/// answers `nil` (`first`, `last`, `popLast`). A read by a name (`x[i]`) is not found: it is as often a dictionary's, which answers `nil`.
extension NoTrapGuardTests {
    private static func index(_ file: String, _ snippet: String, _ why: String) -> Exception {
        Exception(file: file, kind: "index", snippet: snippet, why: why)
    }

    static let indexReads: [Exception] = [
        index("AgencyKit/Sources/AgencyAPI/Telemetry/RouteTemplates.swift", "template, parts[0], parts[1]", "`guard parts.count == 2` on the line before"),
        index("AgencyKit/Sources/AgencyAPI/Wire/ProjectsProgress.swift", "hours[hours.count - 1]", "`guard !hours.isEmpty` above refuses a list with nothing in it"),
        index("AgencyKit/Sources/AgencyKit/Access/AccessHandoff.swift", "String(segments[1])", "`segments.count == 3` in the same guard, before it"),
        index("AgencyKit/Sources/AgencyModel/Icons/IconSheet.swift", "attributes(of: symbol[0])", "`symbol` is the capture groups of a pattern that has two, and `matches` makes one string for each group (`1..<numberOfRanges`)"),
        index("AgencyKit/Sources/AgencyModel/Icons/IconSheet.swift", "let body = symbol[1]", "the same pattern has two groups, so each match has two strings"),
        index("AgencyKit/Sources/AgencyModel/Icons/IconSheet.swift", "part($0[0], attributes(of: $0[1])", "the pattern of the shapes has two groups, so each match has two strings"),
        index("AgencyKit/Sources/AgencyModel/Icons/IconSheet.swift", "out[pair[0]] = pair[1]", "the pattern of an attribute has two groups, so each match has two strings"),
        index("AgencyKit/Sources/AgencyModel/Metrics/Latency.swift", "bucketBoundsMs[LatencySeries.bucketBoundsMs.count - 1]", "`bucketBoundsMs` is a constant list of fourteen bounds, which is never empty"),
        index("AgencyKit/Sources/AgencyModel/Notifications/NewsStore.swift", "org: parts[0], team: parts[1]", "`guard parts.count == 2` above"),
        index("AgencyKit/Sources/AgencyModel/Notifications/NewsStore.swift", "let first = events[0]", "`events` is a group of `Dictionary(grouping:)`, and a group has at least the one element that made it"),
        index("AgencyKit/Sources/AgencyModel/Notifications/NewsStore.swift", "pieces.count == 3 ? (pieces[0], pieces[1], pieces[2])", "the same expression tests `pieces.count == 3` first"),
        index("AgencyKit/Sources/AgencyModel/Notifications/NewsStore.swift", "$0.id == pieces[0]", "`guard pieces.count == 2` on the line before"),
        index("AgencyKit/Sources/AgencyModel/Notifications/NewsStore.swift", "state: pieces[1]", "`guard pieces.count == 2` above"),
        index("AgencyKit/Sources/AgencyModel/Outcomes/NumberCheck.swift", "isAsciiDigits(parts[0]), parts.count == 1 || isAsciiDigits(parts[1])", "`!parts.isEmpty` in the guard above, and `parts[1]` only after `parts.count == 1 ||`"),
        index("AgencyKit/Sources/AgencyModel/Outcomes/NumberCheck.swift", "!parts[0].isEmpty || (parts.count == 2 && !parts[1].isEmpty)", "`!parts.isEmpty` in the guard above, and `parts[1]` only behind `parts.count == 2`"),
        index("AgencyKit/Sources/AgencyModel/Outcomes/NumberCheck.swift", "parts.count == 3, parts[0].count == 4", "the same guard says `parts.count == 3` first"),
        index("AgencyKit/Sources/AgencyModel/Outcomes/NumberCheck.swift", "let year = Int(parts[0]), let month = Int(parts[1])", "the second line of the guard that begins with `parts.count == 3`"),
        index("AgencyKit/Sources/AgencyModel/Outcomes/NumberCheck.swift", "year: parts[0] - 10, month: parts[1], day: parts[2]", "`guard parts.count == 3` above"),
        index("AgencyKit/Sources/AgencyModel/Outcomes/OutcomeFormat.swift", "parts.count == 3, let year = Int(parts[0])", "the same guard says `parts.count == 3` first"),
        index("AgencyKit/Sources/AgencyModel/Outcomes/OutcomesStore.swift", "org: parts[0], kpi: parts[1]", "`guard parts.count == 2` above"),
        index("AgencyKit/Sources/AgencyModel/Outcomes/TrendLayout.swift", "parts.count == 3, let year = Int(parts[0])", "the same guard says `parts.count == 3` first"),
        index("AgencyKit/Sources/AgencyModel/SignIn/SignInExchange.swift", "pair.count == 2, fields[String(pair[0])]", "the same guard says `pair.count == 2` first"),
        index("AgencyKit/Sources/AgencyModel/SignIn/SignInExchange.swift", "fields[String(pair[0])] = String(pair[1])", "the guard on the line before returns unless `pair.count == 2`"),
        index("AgencyKit/Sources/AgencyModel/Talk/Identity.swift", "characters[1..<digitsStart]", "`letter` came from `characters.first`, and the guard above keeps `1 <= digitsStart < characters.count`"),
        index("AgencyKit/Sources/AgencyModel/TextLinks/GitHubRepository.swift", "String(parts[0]), name: String(parts[1])", "`guard parts.count == 2` on the line before"),
        index("AgencyKit/Sources/AgencyModel/TextLinks/LinkTarget.swift", "(1...5).contains(parts[1].count)", "`guard parts.count == 2 else { return true }` on the line before"),
        index("AgencyKit/Sources/AgencyModel/TextLinks/LinkTarget.swift", "switch (octets[0], octets[1])", "`isReserved` is private and called once, with what `decimalOctets` returns, which is four octets or nothing"),
        index("AgencyKit/Sources/AgencyModel/Wording/JaFormat.swift", "\"\\(parts[1])月\\(parts[2])日\"", "`guard parts.count == 3` on the line before"),
        index("AgencyKit/Sources/AgencyModel/Wording/JaPairing.swift", "labels.count == 1 ? labels[0]", "the same expression tests `labels.count == 1` first"),
        index("AgencyKit/Sources/AgencyProtocol/DecisionEnvelope.swift", "isHead(bytes[0])", "`(1...40).contains(bytes.count)` in the same expression, before it"),
        index("AgencyKit/Sources/AgencyProtocol/Ed25519Points.swift", "y[31] &= 0x7f", "`y` is a copy of the key, and `guard key.count == 32` is above"),
        index("AgencyKit/Sources/AgencyProtocol/Ed25519Points.swift", "y[31] == 0x7f && y[1...30]", "`y` has 32 bytes (`guard key.count == 32` above), so 0, 1 to 30 and 31 are in it"),
        index("AgencyKit/Sources/AgencyProtocol/Ed25519Points.swift", "[y[0] - 0xed]", "`y` has 32 bytes (`guard key.count == 32` above)"),
        index("AgencyKit/Sources/AgencyProtocol/IdForm.swift", "isLowerOrDigit(scalars[0])", "`(1...40).contains(scalars.count)` in the guard above"),
        index("AgencyKit/Sources/AgencyProtocol/LowSSignature.swift", "Array(bytes[32...])", "`guard raw.count == 64` above, and `bytes` is a copy of `raw`"),
        index("AgencyKit/Sources/AgencyProtocol/LowSSignature.swift", "Data(bytes[..<32])", "`guard raw.count == 64` above, and `bytes` is a copy of `raw`"),
        index("AgencyKit/Sources/AgencyProtocol/MessageBody.swift", "isAlphanumeric(bytes[0])", "`(1...120).contains(bytes.count)` in the same expression, before it"),
        index("AgencyKit/Sources/AgencyUI/Devices/CustodyFixSheet.swift", "fix.others[0].label", "the same expression tests `fix.others.count == 1` first"),
        index("AgencyKit/Sources/AgencyUI/OrgUnits/EnterNumberSheet.swift", "year: parts[0], month: parts[1], day: parts[2]", "`guard parts.count == 3` on the line before"),
        index("AgencyKit/Sources/AgencyUI/OrgUnits/TrendView.swift", "line.move(to: places[0])", "inside `if places.count > 1`"),
        index("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTaskDetailView.swift", "subviews[0].place(", "`placeSubviews` returns unless `subviews.count == 2`, on its first line"),
        index("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTaskDetailView.swift", "subviews[1].place(", "`placeSubviews` returns unless `subviews.count == 2`, on its first line"),
        index("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTaskDetailView.swift", "subviews[0].sizeThatFits(", "`sizes` is called from `sizeThatFits` and `placeSubviews` only, each after its `guard subviews.count == 2`"),
        index("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTaskDetailView.swift", "subviews[1].sizeThatFits(", "`sizes` is called from `sizeThatFits` and `placeSubviews` only, each after its `guard subviews.count == 2`"),
        index("Shared/Native/SecureEnclaveSigner.swift", "signEach([text], reason: reason)[0]", "`signEach` returns one signature for each text, made by a `map`, or throws"),
        index("scripts/make-icon.swift", "CommandLine.arguments[1]", "`guard CommandLine.arguments.count == 2` on the line before; the tool is not part of the app"),
    ]
}
