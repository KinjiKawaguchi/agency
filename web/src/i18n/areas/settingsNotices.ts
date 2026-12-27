// The words of the settings' page of notifications, loaded by the files that read them (see ../registry.ts).
import { settingsNotices } from '../en/settingsNotices'
import { settingsNotices as jaSettingsNotices } from '../ja/settingsNotices'
import { registerWords } from '../registry'

registerWords('settingsNotices', { en: settingsNotices, ja: jaSettingsNotices })
