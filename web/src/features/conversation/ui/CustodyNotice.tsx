import { useDeviceCustody } from '@/device/useDecide'
import { useI18n } from '@/i18n'
import { custodyNote } from '../model/custodyNote'
import { participantEntry, useTalkableAgents } from '@/entities/conversation'
import './conversation.css'
import '@/i18n/areas/talk'

interface Props {
  org: string
  team: string
  talkWith: string
}

/** What the team's setting means for this device's key, said above the conversation before anyone writes; nothing when the team takes this device's key. */
export function CustodyNotice({ org, team, talkWith }: Props) {
  const { t } = useI18n()
  const words = t.talk.composer
  const custody = useDeviceCustody(org)
  const agent = participantEntry(useTalkableAgents(), org, team, talkWith)
  // The page is offered only once the list is read, so what the list does not say of the agent is something the node did not say (or a list that failed to read).
  const note = custodyNote(agent, custody)
  if (note === undefined) return null
  return (
    <p className="talk-rule talk-custody" role="note">
      {note.kind === 'off' ? words.custodyOff : note.kind === 'takes' ? words.custodyTakes(note.takes.map((one) => words.custodyNames[one]), words.custodyNames[note.own]) : note.own === 'file' ? words.custodyFile : words.custodyBrowser}
    </p>
  )
}
