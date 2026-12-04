package agency.android.app.talk.voice

import android.content.Context

internal class AndroidVoiceFactory(private val context: Context) : VoiceFactory {
    fun available(): VoiceMode? = null
    override fun create(mode: VoiceMode): VoiceSession = throw UnsupportedOperationException()
}
