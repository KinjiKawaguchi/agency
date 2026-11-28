// The words of the Talk area, loaded by the files that read them (see ../registry.ts).
import { talk } from '../en/talk'
import { talk as jaTalk } from '../ja/talk'
import { registerWords } from '../registry'

registerWords('talk', { en: talk, ja: jaTalk })
