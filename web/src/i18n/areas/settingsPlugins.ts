// The words of the settings' plugin pane, loaded by the files that read them (see ../registry.ts).
import { settingsPlugins } from '../en/settingsPlugins'
import { settingsPlugins as jaSettingsPlugins } from '../ja/settingsPlugins'
import { registerWords } from '../registry'

registerWords('settingsPlugins', { en: settingsPlugins, ja: jaSettingsPlugins })
