// The words of the inboxNotices area, loaded by the files that read them (see ../registry.ts).
import { inboxNotices } from '../en/inboxNotices'
import { inboxNotices as jaInboxNotices } from '../ja/inboxNotices'
import { registerWords } from '../registry'

registerWords('inboxNotices', { en: inboxNotices, ja: jaInboxNotices })
