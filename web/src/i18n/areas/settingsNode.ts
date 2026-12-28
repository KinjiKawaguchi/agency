// The words of the settings' page of home nodes, loaded by the files that read them (see ../registry.ts).
import { settingsNode } from '../en/settingsNode'
import { settingsNode as jaSettingsNode } from '../ja/settingsNode'
import { registerWords } from '../registry'

registerWords('settingsNode', { en: settingsNode, ja: jaSettingsNode })
