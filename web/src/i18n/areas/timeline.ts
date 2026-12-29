// The words of an agent's timeline, loaded by the files that read them (see ../registry.ts).
import { timeline } from '../en/timeline'
import { timeline as jaTimeline } from '../ja/timeline'
import { registerWords } from '../registry'

registerWords('timeline', { en: timeline, ja: jaTimeline })
