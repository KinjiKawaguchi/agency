// The words of the page of an invite, loaded by the files that read them (see ../registry.ts).
import { claim } from '../en/claim'
import { claim as jaClaim } from '../ja/claim'
import { registerWords } from '../registry'

registerWords('claim', { en: claim, ja: jaClaim })
