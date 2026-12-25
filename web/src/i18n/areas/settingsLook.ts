// The words of the settings' page of display and input, loaded by the files that read them (see ../registry.ts).
import { settingsLook } from '../en/settingsLook'
import { settingsLook as jaSettingsLook } from '../ja/settingsLook'
import { registerWords } from '../registry'

registerWords('settingsLook', { en: settingsLook, ja: jaSettingsLook })
