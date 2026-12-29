import { useDeviceCustody } from '@/device/useDecide'
import { participantEntry, useTalkableAgents } from '@/entities/conversation'
import { useI18n } from '@/i18n'
import type { Messages } from '@/i18n/en'
import { custodyNote } from '../../model/custodyNote'
import { DockNotice } from '../DockNotice'
import '@/i18n/areas/talk'

interface Props {
  org: string
  team: string
  talkWith: string
}

type Note = NonNullable<ReturnType<typeof custodyNote>>

function wordsOf(t: Messages, note: Note): { what: string; why: string } {
  const words = t.talk.composer
  if (note.kind === 'off') return { what: words.custodyLead.off, why: words.custodyOff }
  if (note.kind === 'takes') return { what: words.custodyLead.takes, why: words.custodyTakes(note.takes.map((one) => words.custodyNames[one]), words.custodyNames[note.own]) }
  return { what: words.custodyLead.may, why: note.own === 'file' ? words.custodyFile : words.custodyBrowser }
}

/** What the team's setting means for this device's key, said over the box before anyone writes; nothing when the team takes this device's key. */
export function CustodyNotice({ org, team, talkWith }: Props) {
  const { t } = useI18n()
  const custody = useDeviceCustody(org)
  const agent = participantEntry(useTalkableAgents(), org, team, talkWith)
  // The page is offered only once the list is read, so what the list does not say of the agent is something the node did not say (or a list that failed to read).
  const note = custodyNote(agent, custody)
  return note === undefined ? null : <DockNotice {...wordsOf(t, note)} role="note" className="talk-custody" />
}
