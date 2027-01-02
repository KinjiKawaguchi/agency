import { useMemo } from 'react'
import type { HistoryEntry } from '@/api/clientApi'
import { sayingOf } from '@/entities/org-change'
import { useI18n } from '@/i18n'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'
import { KindIcon } from '../kind/KindIcon'
import type { KindFilter, OwnWords } from './historyLines'
import { namesIn } from './names'
import '@/i18n/areas/history'

const FILTERS: readonly KindFilter[] = ['all', 'added', 'changed', 'removed']

/** The words the page itself says of the entries of a history. */
export function useOwnWords(entries: readonly HistoryEntry[]): OwnWords {
  const words = useI18n().t.history
  return useMemo(() => {
    const names = namesIn(entries)
    return {
      sayingOf: (fields) => sayingOf(fields, names, words),
      subjectOf: (about) => Object.hasOwn(words.subjects, about) ? words.subjects[about as keyof typeof words.subjects] : undefined,
      recovery: words.usedRecovery,
    }
  }, [entries, words])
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
