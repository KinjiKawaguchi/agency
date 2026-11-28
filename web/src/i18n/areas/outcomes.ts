// The words of the outcomes area, loaded by the files that read them (see ../registry.ts).
import { outcomes } from '../en/outcomes'
import { outcomes as jaOutcomes } from '../ja/outcomes'
import { registerWords } from '../registry'

registerWords('outcomes', { en: outcomes, ja: jaOutcomes })
