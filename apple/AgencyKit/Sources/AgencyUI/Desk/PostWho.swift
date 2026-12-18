#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// Who wrote a post and how long ago, the line that opens it.
struct PostWho: View {
    let name: String
    let at: Instant
    let now: Date

    var body: some View {
        HStack(spacing: 8) {
            Text(name).font(.footnote.weight(.bold))
            Text(Ago.text(from: at.date, now: now)).font(.footnote).foregroundStyle(.secondary)
            Spacer(minLength: 0)
        }
    }
}
#endif
