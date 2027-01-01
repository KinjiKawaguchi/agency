import '@/i18n/areas/talk'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { LaterInfo } from '@/shared/LaterInfo'
import type { CustodyNote } from '../../model/custodyNote'
import { DockNotice } from '../DockNotice'
import '@/i18n/areas/chatState'

/** A known restriction takes the place of the box. An incomplete list only warrants a warning. */
export function CustodyNotice({ note, team }: { note: CustodyNote; team: string }) {
  const { t } = useI18n()
  const words = t.talk.composer
  const chat = t.chatState
  if (note.kind === 'generic') {
    return <DockNotice what={words.custodyLead.may} why={note.own === 'file' ? words.custodyFile : words.custodyBrowser} role="note" className="talk-custody" />
  }
  const appsOnly = note.kind === 'takes' && note.takes.length === 1 && note.takes[0] === 'hardware'
  const what = note.kind === 'off' ? chat.closed(team) : appsOnly ? chat.apps(team) : words.custodyLead.takes
  const why = note.kind === 'off' ? chat.closedWhy : appsOnly ? chat.appsWhy : words.custodyTakes(note.takes.map((one) => words.custodyNames[one]), words.custodyNames[note.own])
  return (
    <div className="talk-closed" role="note">
      <Icon name="devices" />
      <p>{what}</p>
      <LaterInfo label={t.talk.more(what)}>{why}</LaterInfo>
    </div>
  )
}
