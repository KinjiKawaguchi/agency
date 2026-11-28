// The words of the live area, loaded by the files that read them (see ../registry.ts).
import { live } from '../en/live'
import { live as jaLive } from '../ja/live'
import { registerWords } from '../registry'

registerWords('live', { en: live, ja: jaLive })
