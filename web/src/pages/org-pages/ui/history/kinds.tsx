import type { ChangeKind, ChangeSubject } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/names'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'
import type { KindFilter, OwnWords } from './historyLines'
import '@/i18n/areas/history'

const ICONS = { added: 'add', changed: 'edit', removed: 'remove' } as const satisfies Record<ChangeKind, IconName>
const FILTERS: readonly KindFilter[] = ['all', 'added', 'changed', 'removed']

/** The words the page itself says of an entry. A subject this app does not know has none: the node's sentence then says it alone. */
export function useOwnWords(): OwnWords {
  const { subjects, usedRecovery } = useI18n().t.history
  return { subjectOf: (about) => (Object.hasOwn(subjects, about) ? subjects[about as ChangeSubject] : undefined), recovery: usedRecovery }
}

/** What was done, by a shape and a colour. `label` says it where no word stands beside it. */
export const KindIcon = ({ kind, label }: { kind: ChangeKind; label?: string }) => (
  <span className="hs-kind" data-kind={kind} {...(label === undefined ? {} : { role: 'img', 'aria-label': label })}>
    <Icon name={ICONS[kind]} />
  </span>
)

export function KindFilters({ kind, onKind }: { kind: KindFilter; onKind: (kind: KindFilter) => void }) {
  const text = useI18n().t.history
  const choose = (pressed: readonly string[]) => {
    const next = FILTERS.find((one) => one === pressed[0])
    if (next !== undefined) onKind(next)
  }
  return (
    <ToggleGroup className="find-filters" aria-label={text.kind} variant="outline" size="sm" value={[kind]} onValueChange={choose}>
      {FILTERS.map((one) => (
        <ToggleGroupItem key={one} value={one}>
          {one === 'all' ? null : <KindIcon kind={one} />}
          {one === 'all' ? text.all : text.kinds[one]}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}
