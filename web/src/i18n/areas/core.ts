// The words every page needs: the frame, the first screens and what they say aloud. Loaded with the provider (see ../registry.ts).
import { app, nav, settings, person, time, loading } from '../en/shell'
import { desk } from '../en/desk'
import { devices } from '../en/devices'
import { notices } from '../en/notices'
import { claim } from '../en/claim'
import { install } from '../en/install'
import { icons } from '../en/icons'
import { app as jaApp, nav as jaNav, settings as jaSettings, person as jaPerson, time as jaTime, loading as jaLoading } from '../ja/shell'
import { desk as jaDesk } from '../ja/desk'
import { devices as jaDevices } from '../ja/devices'
import { notices as jaNotices } from '../ja/notices'
import { claim as jaClaim } from '../ja/claim'
import { install as jaInstall } from '../ja/install'
import { icons as jaIcons } from '../ja/icons'
import { registerWords } from '../registry'

registerWords('app', { en: app, ja: jaApp })
registerWords('nav', { en: nav, ja: jaNav })
registerWords('settings', { en: settings, ja: jaSettings })
registerWords('person', { en: person, ja: jaPerson })
registerWords('time', { en: time, ja: jaTime })
registerWords('loading', { en: loading, ja: jaLoading })
registerWords('desk', { en: desk, ja: jaDesk })
registerWords('devices', { en: devices, ja: jaDevices })
registerWords('notices', { en: notices, ja: jaNotices })
registerWords('claim', { en: claim, ja: jaClaim })
registerWords('install', { en: install, ja: jaInstall })
registerWords('icons', { en: icons, ja: jaIcons })
