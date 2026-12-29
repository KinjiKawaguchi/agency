// The words of the question before a device is removed, loaded by the files that read them (see ../registry.ts).
import { deviceRemoval } from '../en/deviceRemoval'
import { deviceRemoval as jaDeviceRemoval } from '../ja/deviceRemoval'
import { registerWords } from '../registry'

registerWords('deviceRemoval', { en: deviceRemoval, ja: jaDeviceRemoval })
