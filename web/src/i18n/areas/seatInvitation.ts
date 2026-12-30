// The words of the seat area, loaded by the files that read them (see ../registry.ts).
import { seatInvitation } from '../en/seatInvitation'
import { seatInvitation as jaSeat } from '../ja/seatInvitation'
import { registerWords } from '../registry'

registerWords('seatInvitation', { en: seatInvitation, ja: jaSeat })
