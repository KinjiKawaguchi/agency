import '@/i18n/areas/inboxPage'
import { useId } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/registry'
import { RadioGroup, RadioGroupItem } from '@/shared/ui/radio-group'
import { SORTS, type Conditions, type Sort } from '../../../model/conditions'
import '@/shared/ui/pick-tree.css'
import './pick.css'

/** The order by time, and the one by the participants who wait. */
const SORT_ICONS: Readonly<Record<Sort, IconName>> = { recent: 'newest', oldest: 'newest', waiting: 'people' }

/** The orders the list can stand in, to choose one. */
export function SortChoice({ conditions, onChange }: { conditions: Conditions; onChange: (next: Conditions) => void }) {
  const { t } = useI18n()
  const text = t.inboxPage.filters
  const name = useId()
  const words: Record<Sort, string> = { recent: text.sortNewest, oldest: text.sortOldest, waiting: text.sortWaiting }
  const choose = (value: unknown): void => {
    const sort = SORTS.find((one) => one === value)
    if (sort !== undefined) onChange({ ...conditions, sort })
  }
  return (
    <RadioGroup className="sort-choice" aria-label={text.sort} value={conditions.sort} onValueChange={choose}>
      {SORTS.map((sort) => (
        <label key={sort} className="pick-row" data-order={sort}>
          <RadioGroupItem value={sort} aria-labelledby={`${name}-${sort}`} />
          <Icon name={SORT_ICONS[sort]} />
          <span className="pick-name" id={`${name}-${sort}`}>
            {words[sort]}
          </span>
          {conditions.sort === sort ? <Icon name="check" /> : null}
        </label>
      ))}
    </RadioGroup>
  )
}
