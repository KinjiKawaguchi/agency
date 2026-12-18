import AgencyKit
import AgencyModel
import AgencyUI
import SwiftUI

/// Asks for the home node address on the first launch.
struct SetupView: View {
    let onSave: (HomeNodeURL) -> Void

    @State private var input = ""
    @State private var errorMessage: String?
    @FocusState private var isFieldFocused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Spacer()
            Text("Agency")
                .font(.largeTitle.bold())
            Text(Ja.Setup.prompt)
                .foregroundStyle(.secondary)
            TextField(Ja.Setup.example, text: $input)
                #if os(iOS)
                .keyboardType(.URL)
                .textContentType(.URL)
                .textInputAutocapitalization(.never)
                #endif
                .autocorrectionDisabled()
                .submitLabel(.go)
                .focused($isFieldFocused)
                .onSubmit(connect)
                .roundField(focused: $isFieldFocused)
                // An address that is being corrected is no longer the one that was refused.
                .onChange(of: input) { errorMessage = nil }
            if let errorMessage { ErrorNotice(errorMessage) }
            Button(Ja.Setup.connect, action: connect)
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(input.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            Spacer()
            Spacer()
        }
        .padding(24)
        .frame(maxWidth: 480)
        .onAppear { isFieldFocused = true }
    }

    private func connect() {
        do {
            onSave(try HomeNodeURL(validating: input))
        } catch let error as HomeNodeURLError {
            errorMessage = Ja.Setup.problem(error)
        } catch {
            errorMessage = Ja.Setup.problem(.invalid)
        }
    }
}
