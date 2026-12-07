package agency.android.app.settings.voice

import agency.android.talk.voice.VoiceService
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.database.ContentObserver
import android.os.Handler
import android.os.Looper
import android.provider.Settings

/** Reads Android's selected recognition app; this boundary never receives audio. */
internal class DefaultVoiceService(private val context: Context) {
    fun component(): ComponentName? = try {
        Settings.Secure.getString(context.contentResolver, "voice_recognition_service")
            ?.let(ComponentName::unflattenFromString)
            ?.takeIf { VoiceService.validPackage(it.packageName) && it.className.isNotBlank() }
    } catch (_: RuntimeException) { null }

    fun read(): VoiceService? {
        val component = component() ?: return null
        val label = try {
            val info = context.packageManager.getApplicationInfo(component.packageName, 0)
            if (info.nonLocalizedLabel == null && info.labelRes == 0) null
            else context.packageManager.getApplicationLabel(info).toString()
        } catch (_: PackageManager.NameNotFoundException) { null }
          catch (_: RuntimeException) { null }
        return VoiceService(component.packageName, label)
    }

    fun observe(changed: () -> Unit): () -> Unit {
        val observer = object : ContentObserver(Handler(Looper.getMainLooper())) {
            override fun onChange(selfChange: Boolean) = changed()
        }
        context.contentResolver.registerContentObserver(
            Settings.Secure.getUriFor("voice_recognition_service"), false, observer)
        return { context.contentResolver.unregisterContentObserver(observer) }
    }
}
