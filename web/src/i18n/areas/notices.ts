// The words of the notices, loaded by the file that says them (see ../registry.ts).
import { notices } from '../en/notices'
import { notices as jaNotices } from '../ja/notices'
import { registerWords } from '../registry'

registerWords('notices', { en: notices, ja: jaNotices })
