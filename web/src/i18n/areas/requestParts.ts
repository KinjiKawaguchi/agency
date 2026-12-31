// The words of what is opened from the head of a request, loaded by the files that read them (see ../registry.ts).
import { requestParts } from '../en/requestParts'
import { requestParts as jaRequestParts } from '../ja/requestParts'
import { registerWords } from '../registry'

registerWords('requestParts', { en: requestParts, ja: jaRequestParts })
