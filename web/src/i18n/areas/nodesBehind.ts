// The words of the nodesBehind area, loaded by the files that read them (see ../registry.ts).
import { nodesBehind } from '../en/nodesBehind'
import { nodesBehind as jaNodesBehind } from '../ja/nodesBehind'
import { registerWords } from '../registry'

registerWords('nodesBehind', { en: nodesBehind, ja: jaNodesBehind })
