package agency.android.app.talk.storage

import agency.android.app.talk.drafts.MessageDraftStore
import agency.android.app.talk.outbox.MessageStore

/** The host owns both stores for the lifetime of its admitted session. */
internal class HostTalkStorage(val messages: MessageStore, val drafts: MessageDraftStore)
