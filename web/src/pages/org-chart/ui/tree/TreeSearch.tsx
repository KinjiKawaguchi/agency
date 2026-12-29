import { useMemo, useState, type ReactNode } from 'react'
import type { OrgChart } from '@/api/clientApi'
import { memberNamed, WhoCard } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { Face } from '@/people/Face'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainInput } from '@/shared/ui/plain-input'
import type { UnitTree } from '../../model/unitModel'
import { MOST_HITS, searchTree, type UnitHit } from './unitSearch'
import '@/shared/ui/theme.css'
import './treeSearch.css'
import '@/i18n/areas/orgUnits'

interface Props {
  org: string
  chart: OrgChart
  tree: UnitTree
  /** Opens a match; the words are gone and the tree is back once it is drawn. */
  onOpen: (hit: UnitHit) => void
  /** The tree, hidden and not taken away while words are typed, so that it comes back folded and scrolled as it was. */
  children: ReactNode
}

function Hit({ org, hit, onOpen }: { org: string; hit: UnitHit; onOpen: () => void }) {
  const { t } = useI18n()
  const drawn = (
    <>
      {hit.kind === 'member' ? <Face label={hit.label} kind={hit.member.kind === 'agent' ? 'agent' : 'human'} size="sm" /> : null}
      <span className="unit-hit-words">
        <span className="unit-hit-name">{hit.label}</span>
        {hit.path.length === 0 ? null : <span className="unit-hit-path">{hit.path.join(t.orgUnits.search.between)}</span>}
      </span>
    </>
  )
  return (
    <li>
      <PlainButton look="bare" className="unit-hit" onClick={onOpen}>
        {hit.kind === 'member' ? <WhoCard who={memberNamed(org, hit.member)}>{drawn}</WhoCard> : drawn}
      </PlainButton>
    </li>
  )
}

/** The search over an org's tree: a field, and while words are in it the units and members it finds, in place of the tree. */
export function TreeSearch({ org, chart, tree, onOpen, children }: Props) {
  const { t } = useI18n()
  const text = t.orgUnits.search
  const [query, setQuery] = useState('') // stand-in-ok(device): what the viewer has typed so far
  const isSearching = query.trim() !== ''
  const hits = useMemo(() => searchTree(chart, tree, query), [chart, tree, query])
  const open = (hit: UnitHit): void => {
    setQuery('')
    onOpen(hit)
  }
  return (
    <>
      <div className="unit-seek">
        <Icon name="search" />
        <PlainInput type="search" className="unit-search" value={query} placeholder={text.field} aria-label={text.field} autoComplete="off" onChange={(event) => setQuery(event.target.value)} />
      </div>
      <p className="unit-found" role="status">
        {!isSearching ? null : hits.length === 0 ? text.none : text.found(hits.length)}
      </p>
      {hits.length === 0 ? null : (
        <ul className="unit-hits" aria-label={text.results}>
          {hits.slice(0, MOST_HITS).map((hit) => (
            <Hit key={hit.kind === 'unit' ? `unit/${hit.id}` : `member/${hit.member.id}`} org={org} hit={hit} onOpen={() => open(hit)} />
          ))}
        </ul>
      )}
      {hits.length > MOST_HITS ? <p className="unit-found">{text.more(hits.length - MOST_HITS)}</p> : null}
      <div hidden={isSearching}>{children}</div>
    </>
  )
}
