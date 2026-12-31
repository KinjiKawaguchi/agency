// The words every page needs: the frame, the first screens and what they say aloud. Loaded with the provider (see ../registry.ts).
import { app, nav, menuCounts, settings, person, time, loading } from '../en/shell'
import { desk } from '../en/desk'
import { devices } from '../en/devices'
import { icons } from '../en/icons'
import { app as jaApp, nav as jaNav, menuCounts as jaMenuCounts, settings as jaSettings, person as jaPerson, time as jaTime, loading as jaLoading } from '../ja/shell'
import { desk as jaDesk } from '../ja/desk'
import { devices as jaDevices } from '../ja/devices'
import { icons as jaIcons } from '../ja/icons'
import { registerWords } from '../registry'

registerWords('app', { en: app, ja: jaApp })
registerWords('nav', { en: nav, ja: jaNav })
registerWords('menuCounts', { en: menuCounts, ja: jaMenuCounts })
registerWords('settings', { en: settings, ja: jaSettings })
registerWords('person', { en: person, ja: jaPerson })
registerWords('time', { en: time, ja: jaTime })
registerWords('loading', { en: loading, ja: jaLoading })
registerWords('desk', { en: desk, ja: jaDesk })
registerWords('devices', { en: devices, ja: jaDevices })
registerWords('icons', { en: icons, ja: jaIcons })
