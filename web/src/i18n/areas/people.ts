// The words of the people area, loaded by the files that read them (see ../registry.ts).
import { people } from '../en/people'
import { people as jaPeople } from '../ja/people'
import { registerWords } from '../registry'

registerWords('people', { en: people, ja: jaPeople })
