package agency.android.app

import agency.android.app.admission.Admission
import agency.android.app.admission.buildAdmission
import agency.android.client.node.AppRelease
import android.app.Application
import agency.android.app.desk.HostModel
import agency.android.app.enrollment.*
import agency.android.app.decisions.*
import agency.android.app.signing.*
import agency.android.app.talk.host.HostMessageFactory
import agency.android.app.talk.signing.*
import agency.android.app.talk.storage.*
import agency.android.app.talk.drafts.androidMessageDraftStore
import agency.android.app.talk.outbox.androidMessageStore
import agency.android.inbox.InboxWords
import agency.android.talk.TalkWords

/** One admitted coordinator across all Activities; no Activity owns or cancels its writers. */
open class AgencyApplication : Application() {
    internal val voicePreferences by lazy {
        agency.android.app.settings.voice.VoicePreferences(
            agency.android.app.settings.voice.FileVoiceChoiceStore(java.io.File(noBackupFilesDir, "voice")))
    }
    internal val hostModel: HostModel by lazy { createHostModel() }

    private fun createHostModel(): HostModel {
        val keys = androidDeviceKeys(this)
        val signing = androidSigningKeys(this)
        val preferences = getSharedPreferences("decision-preferences", MODE_PRIVATE)
        val decisions = HostDecisionFactory(androidDecisionStore(this), keys, signing,
            AndroidDecisionAuthentication(this), { preferences.getBoolean("confirm-before", true) },
            { preferences.edit().putBoolean("confirm-before", it).apply() },
            removalAuthentication = agency.android.app.devices.AndroidDeviceRemovalAuthentication(this),
            heldApprovalAuthentication = agency.android.app.held.AndroidHeldApprovalAuthentication(this))
        val messages = HostMessageFactory(keys, signing, MessageAuthentication { signature, confirmation ->
            val language = resources.configuration.locales[0].language
            AndroidMessageAuthentication(this, TalkWords.forLanguage(language), InboxWords.forLanguage(language))
                .authenticate(signature, confirmation)
        })
        return HostModel(admission, Enrollment(keys), decisions = decisions, messages = messages,
            talkStorage = HostTalkStorage(androidMessageStore(this), androidMessageDraftStore(this), androidTalkRetirements(this)),
            notices = notices)
    }

    internal open val notices: agency.android.app.notices.HostNotices by lazy { agency.android.app.notices.AndroidHostNotices(this) }

    internal open val admission: Admission by lazy {
        buildAdmission(this, AppRelease(BuildConfig.VERSION_NAME, BuildConfig.VERSION_CODE.toString()))
    }
}
