// The words of the unreadTeams area, loaded by the files that read them (see ../registry.ts).
import { unreadTeams } from '../en/unreadTeams'
import { unreadTeams as jaUnreadTeams } from '../ja/unreadTeams'
import { registerWords } from '../registry'

registerWords('unreadTeams', { en: unreadTeams, ja: jaUnreadTeams })
