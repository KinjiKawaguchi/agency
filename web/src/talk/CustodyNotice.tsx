// reading-exception(2027-01-31, #1733): read with the query's own result, not yet through the reading type
import { useQuery } from '@tanstack/react-query'
import { useApi } from '../api/context'
import { conversationsQuery } from '../api/queries'
import { useDeviceCustody } from '../device/useDecide'
import { useI18n } from '../i18n'
import { custodyNote } from './custodyNote'
import './talk.css'
import '../i18n/areas/talk'

interface Props {
  org: string
  team: string
  talkWith: string
}

/** What the team's setting means for this device's key, said above the conversation before anyone writes; nothing when the team takes this device's key. */
export function CustodyNotice({ org, team, talkWith }: Props) {
  const { t } = useI18n()
  const words = t.talk.composer
  const api = useApi()
  const custody = useDeviceCustody(org)
  const list = useQuery(conversationsQuery(api))
  const agent = list.data?.agents.find((one) => one.org === org && one.team === team && one.talkWith === talkWith)
  // The page is offered only once the list is read, so what the list does not say of the agent is something the node did not say (or a list that failed to read).
  const note = custodyNote(agent, custody)
  if (note === undefined) return null
  return (
    <p className="talk-rule talk-custody" role="note">
      {note.kind === 'off' ? words.custodyOff : note.kind === 'takes' ? words.custodyTakes(note.takes.map((one) => words.custodyNames[one]), words.custodyNames[note.own]) : note.own === 'file' ? words.custodyFile : words.custodyBrowser}
    </p>
  )
}
