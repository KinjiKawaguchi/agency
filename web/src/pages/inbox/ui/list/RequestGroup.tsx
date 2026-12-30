import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { RequestEntry } from '../../model/entries'
import { GroupBody, GroupHead } from './GroupHead'
import '@/i18n/areas/putOff'
import '@/i18n/areas/inboxPage'
export { default as RequestStatus } from './RequestStatus'

interface GroupProps {
  kind: 'talk' | 'held'
  entries: readonly RequestEntry[]
  isLoading: boolean
  isFolded: boolean
  onToggle: () => void
  rows: (entries: readonly RequestEntry[], label: string) => ReactNode
}

export function RequestGroup({ kind, entries, isLoading, isFolded, onToggle, rows }: GroupProps) {
  const { t } = useI18n()
  const label = kind === 'talk' ? t.putOff.talkGroup : t.putOff.heldGroup
  const unread = kind === 'talk' && isFolded && entries.some(({ item }) => item.inTalk?.isUnread)
  return (
    <section>
      <GroupHead mark={<Icon name={kind === 'talk' ? 'chat' : 'clock'} />} label={label} count={isLoading ? undefined : entries.length} isFolded={isFolded} onToggle={onToggle}>
        {unread ? <span className="inbox-replied"><span className="sr-only">{t.inboxPage.newReply}</span></span> : null}
      </GroupHead>
      <GroupBody folded={isFolded}>{rows(entries, label)}</GroupBody>
    </section>
  )
}

interface GroupsProps extends Pick<GroupProps, 'rows' | 'isLoading'> {
  inTalk: readonly RequestEntry[]
  held: readonly RequestEntry[]
  selected: string | undefined
  isFolded: (kind: GroupProps['kind']) => boolean
  toggle: (kind: GroupProps['kind']) => () => void
}

export function RequestGroups({ inTalk, held, selected, isLoading, isFolded, toggle, rows }: GroupsProps) {
  return (['talk', 'held'] as const).map((kind) => {
    const entries = kind === 'talk' ? inTalk : held
    const folded = isFolded(kind) && !entries.some(({ key }) => key === selected)
    return entries.length === 0 ? null : <RequestGroup key={kind} kind={kind} entries={entries} isLoading={isLoading} isFolded={folded} onToggle={toggle(kind)} rows={rows} />
  })
}
