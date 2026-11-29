// The words of the members area, loaded by the files that read them (see ../registry.ts).
import { members } from '../en/members'
import { members as jaMembers } from '../ja/members'
import { registerWords } from '../registry'

registerWords('members', { en: members, ja: jaMembers })
