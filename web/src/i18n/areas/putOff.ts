// The words of a request that is put off, loaded by the files that read them (see ../registry.ts).
import { putOff } from '../en/putOff'
import { putOff as jaPutOff } from '../ja/putOff'
import { registerWords } from '../registry'

registerWords('putOff', { en: putOff, ja: jaPutOff })
