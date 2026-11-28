// The words of the overview area, loaded by the files that read them (see ../registry.ts).
import { overview } from '../en/overview'
import { overview as jaOverview } from '../ja/overview'
import { registerWords } from '../registry'

registerWords('overview', { en: overview, ja: jaOverview })
