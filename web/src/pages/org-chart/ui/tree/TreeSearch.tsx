import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainInput } from '@/shared/ui/plain-input'
import '@/shared/ui/theme.css'
import './treeSearch.css'
import '@/i18n/areas/orgUnits'

interface Props {
  query: string
  onChange: (query: string) => void
  /** Whether the words leave nothing of the tree. */
  isNothing: boolean
}

/** The search over an org's tree: the words narrow the tree where it stands. */
export function TreeSearch({ query, onChange, isNothing }: Props) {
  const { t } = useI18n()
  const text = t.orgUnits.search
  return (
    <>
      <div className="unit-seek">
        <Icon name="search" />
        <PlainInput type="search" className="unit-search" value={query} placeholder={text.field} aria-label={text.field} autoComplete="off" onChange={(event) => onChange(event.target.value)} />
      </div>
      <p className="unit-found" role="status">
        {isNothing ? text.none : null}
      </p>
    </>
  )
}
