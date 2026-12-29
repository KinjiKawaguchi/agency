import type { ChangeSubject } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'
import { KindIcon } from '../kind/KindIcon'
import type { KindFilter, OwnWords } from './historyLines'
import '@/i18n/areas/history'

const FILTERS: readonly KindFilter[] = ['all', 'added', 'changed', 'removed']

/** The words the page itself says of an entry. A subject this app does not know has none: the node's sentence then says it alone. */
export function useOwnWords(): OwnWords {
  const { subjects, usedRecovery } = useI18n().t.history
  return { subjectOf: (about) => (Object.hasOwn(subjects, about) ? subjects[about as ChangeSubject] : undefined), recovery: usedRecovery }
}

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
