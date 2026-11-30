// The words of the settings screen, loaded by the files that read them (see ../registry.ts).
import { settingsScreen } from '../en/settingsScreen'
import { settingsScreen as jaSettingsScreen } from '../ja/settingsScreen'
import { registerWords } from '../registry'

registerWords('settingsScreen', { en: settingsScreen, ja: jaSettingsScreen })
