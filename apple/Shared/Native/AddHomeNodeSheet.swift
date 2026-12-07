import AgencyKit
import AgencyModel
import AgencyUI
import SwiftUI

/// Asks for the address of a home node (and a name for it) to put on the list.
struct AddHomeNodeSheet: View {
    let onAdd: (HomeNodeURL, String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var address = ""
    @State private var label = ""
    @State private var problem: String?

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(Ja.HomeNodes.addressField, text: $address)
                        #if os(iOS)
                        .keyboardType(.URL)
                        .textInputAutocapitalization(.never)
                        #endif
                        .autocorrectionDisabled()
                    TextField(Ja.HomeNodes.labelField, text: $label)
                } footer: {
                    if let problem { Text(problem).foregroundStyle(.red) }
                }
            }
            .navigationTitle(Ja.HomeNodes.add)
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(Ja.Desk.close) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(Ja.HomeNodes.addConfirm, action: add).disabled(address.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
            }
        }
        .presentationDetents([.medium])
        .roundSheet()
    }

    private func add() {
        do {
            onAdd(try HomeNodeURL(validating: address), label)
            dismiss()
        } catch let error as HomeNodeURLError {
            problem = Ja.Setup.problem(error)
        } catch {
            problem = Ja.Setup.problem(.invalid)
        }
    }
}
