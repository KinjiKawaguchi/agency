import type { ReactNode } from 'react'
import { ToggleGroup, ToggleGroupItem } from '@/shared/ui/toggle-group'

export interface Filter<One extends string> {
  value: One
  word: string
  /** Its drawing, hidden from a screen reader, since the word stands beside it. */
  icon?: ReactNode
}

/** The filters under the search of a list, one of which is always on. */
export function Filters<One extends string>({ label, filters, filter, onFilter }: { label: string; filters: readonly Filter<One>[]; filter: One; onFilter: (filter: One) => void }) {
  const choose = (pressed: readonly string[]) => {
    const next = filters.find(({ value }) => value === pressed[0])
    if (next !== undefined) onFilter(next.value)
  }
  return (
    <ToggleGroup className="find-filters" aria-label={label} variant="outline" size="sm" value={[filter]} onValueChange={choose}>
      {filters.map(({ value, word, icon }) => (
        <ToggleGroupItem key={value} value={value}>
          {icon}
          {word}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}
