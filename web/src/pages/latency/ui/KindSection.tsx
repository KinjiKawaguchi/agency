import { useId } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/names'
import { Info } from '@/shared/ui/info'
import type { Kind, KindGroup, KindId } from '../model/kinds'
import { GroupLine } from './GroupLine'
import { lengthOf, useTimes } from './useTimes'
import '@/i18n/areas/latency'

const ICONS: Readonly<Record<KindId, IconName>> = { reads: 'home', answers: 'more', web: 'browser', ios: 'devices', otherClient: 'devices', calls: 'link' }
const ABOUT = { reads: 'reads', answers: 'answers', web: 'clients', ios: 'clients', otherClient: 'clients', calls: 'calls' } as const

/** What names a group among those of the whole page. */
export const groupId = (kind: Kind, group: KindGroup): string => `${kind.id}/${group.key}`

interface KindSectionProps {
  kind: Kind
  hours: readonly number[]
  /** The groups that are open, by `groupId`. */
  open: readonly string[]
  onToggle: (id: string) => void
}

/** The groups of one kind, on one scale. */
export function KindSection({ kind, hours, open, onToggle }: KindSectionProps) {
  const { t } = useI18n()
  const text = t.latency
  const { ms } = useTimes()
  const id = useId()
  const { limitMs, groups } = kind
  const title = text.kinds[kind.id]
  const most = Math.max(...(limitMs === undefined ? [] : [limitMs * 1.3]), ...groups.map((group) => group.p95).filter((bound) => bound !== undefined).map(lengthOf))
  return (
    <section className="latency-kind" aria-labelledby={id}>
      <header>
        <div>
          <h2 id={id}>
            <Icon name={ICONS[kind.id]} />
            {title}
          </h2>
          <Info label={text.aboutKind(title)}>{text.about[ABOUT[kind.id]]}</Info>
          {limitMs === undefined ? null : <small>{text.limit(ms(limitMs))}</small>}
        </div>
        <span aria-hidden="true">95%</span>
        {[text.median, '99%', text.count, text.errors].map((word) => (
          <span className="latency-more" key={word} aria-hidden="true">
            {word}
          </span>
        ))}
        <span aria-hidden="true" />
      </header>
      <ul>
        {groups.map((group) => {
          const id = groupId(kind, group)
          return <GroupLine key={id} group={group} limitMs={limitMs} most={most} hours={hours} isOpen={open.includes(id)} onToggle={() => onToggle(id)} />
        })}
      </ul>
    </section>
  )
}
