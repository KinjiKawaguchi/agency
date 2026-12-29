import '@/i18n/areas/inboxPage'
import type { Me } from '@/api/clientApi'
import { useI18n } from '@/i18n'
import { filterCount, type Conditions } from '../../../model/conditions'
import { filterTree, sortChoice } from './menus'
import { NarrowMenu } from './NarrowMenu'
import type { Raiser } from './people'

interface NarrowProps {
  me: Me
  /** Whoever raised the requests of the list, to choose among. */
  raisers: readonly Raiser[]
  conditions: Conditions
  onChange: (next: Conditions) => void
}

/** Whose requests are listed, and in what order: two buttons at the end of the heading, each with a dot while its choice is not as given. */
export function Narrow({ me, raisers, conditions, onChange }: NarrowProps) {
  const { t } = useI18n()
  const text = t.inboxPage.filters
  const count = filterCount(conditions)
  const isSorted = conditions.sort !== 'recent'
  const order = conditions.sort === 'oldest' ? text.sortOldest : text.sortWaiting
  return (
    <>
      <NarrowMenu part={filterTree} icon="filter" label={count === 0 ? t.icons.words.filter : text.withCount(t.icons.words.filter, count)} isOn={count > 0}>
        {(FilterTree) => <FilterTree me={me} raisers={raisers} conditions={conditions} onChange={onChange} />}
      </NarrowMenu>
      <NarrowMenu part={sortChoice} icon="sort" label={isSorted ? text.withChoice(t.icons.words.sort, order) : t.icons.words.sort} isOn={isSorted}>
        {(SortChoice) => <SortChoice conditions={conditions} onChange={onChange} />}
      </NarrowMenu>
    </>
  )
}
