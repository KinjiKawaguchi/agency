// The words of the participants of a unit's 状態 tab and of a person's states, loaded by the files that read them (see ../registry.ts).
import { unitParticipants } from '../en/unitParticipants'
import { unitParticipants as jaUnitParticipants } from '../ja/unitParticipants'
import { registerWords } from '../registry'

registerWords('unitParticipants', { en: unitParticipants, ja: jaUnitParticipants })
