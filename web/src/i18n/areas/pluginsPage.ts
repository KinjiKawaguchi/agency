// The words of the page of the plugins, loaded by the files that read them (see ../registry.ts).
import { pluginsPage } from '../en/pluginsPage'
import { pluginsPage as jaPluginsPage } from '../ja/pluginsPage'
import { registerWords } from '../registry'

registerWords('pluginsPage', { en: pluginsPage, ja: jaPluginsPage })
