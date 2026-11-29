// The words of the devices page, loaded by the files that read them (see ../registry.ts).
import { devicesPage } from '../en/devicesPage'
import { devicesPage as jaDevicesPage } from '../ja/devicesPage'
import { registerWords } from '../registry'

registerWords('devicesPage', { en: devicesPage, ja: jaDevicesPage })
