// The words of an open request's own parts, loaded by the files that read them (see ../registry.ts).
import { openRequest } from '../en/openRequest'
import { openRequest as jaOpenRequest } from '../ja/openRequest'
import { registerWords } from '../registry'

registerWords('openRequest', { en: openRequest, ja: jaOpenRequest })
