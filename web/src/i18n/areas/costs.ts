// The words of the costs area, loaded by the files that read them (see ../registry.ts).
import { costs } from '../en/costs'
import { costs as jaCosts } from '../ja/costs'
import { registerWords } from '../registry'

registerWords('costs', { en: costs, ja: jaCosts })
