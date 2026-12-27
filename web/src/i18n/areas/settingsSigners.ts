// The words of the settings' page of the browsers and apps that sign, loaded by the files that read them (see ../registry.ts).
import { settingsSigners } from '../en/settingsSigners'
import { settingsSigners as jaSettingsSigners } from '../ja/settingsSigners'
import { registerWords } from '../registry'

registerWords('settingsSigners', { en: settingsSigners, ja: jaSettingsSigners })
