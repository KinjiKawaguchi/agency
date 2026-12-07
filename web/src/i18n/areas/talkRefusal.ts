// The words of the line under a message that the team's node refused, loaded by the files that read them (see ../registry.ts).
import { talkRefusal } from '../en/talkRefusal'
import { talkRefusal as jaTalkRefusal } from '../ja/talkRefusal'
import { registerWords } from '../registry'

registerWords('talkRefusal', { en: talkRefusal, ja: jaTalkRefusal })
