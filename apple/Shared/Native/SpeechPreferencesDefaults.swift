import AgencyModel
import Foundation

/// The app's defaults on this device, as the place the choices about voice are written (`StoredSpeechPreferences` says which, and what they mean).
struct SpeechPreferencesDefaults: SpeechValues {
    func object(forKey key: String) -> Any? { UserDefaults.standard.object(forKey: key) }
    func set(_ value: Any?, forKey key: String) { UserDefaults.standard.set(value, forKey: key) }
    func removeObject(forKey key: String) { UserDefaults.standard.removeObject(forKey: key) }
}
