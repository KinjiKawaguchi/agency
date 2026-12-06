#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What the person sees when the key that was in use is gone from this phone (the passcode was removed, or the app was restored to another phone): plainly,
/// with the code of the key the node still lists, and one way on. Nothing is made by itself, since a new key is a new device to the node, and the person
/// confirms it, after which the app is added again and the old key is taken out of the list from another device.
public struct KeyGoneCard: View {
    private let gone: KeyGone
    private let onMakeNew: () -> Void
    @State private var confirmsNew = false

    public init(gone: KeyGone, onMakeNew: @escaping () -> Void) {
        self.gone = gone
        self.onMakeNew = onMakeNew
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Image(systemName: "lock.slash").font(.largeTitle).foregroundStyle(.secondary).accessibilityHidden(true)
            Text(Ja.Key.Gone.title).font(.title2.weight(.semibold)).wrapping()
            Text(Ja.Key.Gone.explain(previousCode: gone.previousCode)).font(.body).wrapping()
            Button { confirmsNew = true } label: {
                Text(Ja.Key.Gone.make).font(.headline).frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
        }
        .card()
        .confirmationDialog(Ja.Key.Gone.make, isPresented: $confirmsNew, titleVisibility: .visible) {
            Button(Ja.Device.resetConfirm, action: onMakeNew)
        } message: {
            Text(Ja.Key.Gone.makeExplain)
        }
    }
}
#endif
