import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { PlainButton } from '@/shared/ui/plain-button'
import type { UnitTree } from '../../model/unitModel'
import './only.css'
import '@/i18n/areas/orgUnits'

/** The button at the end of a unit's row that leaves only it, and what is under it, in the tree. */
export function OnlyButton({ name, onPress }: { name: string; onPress: () => void }) {
  const { t } = useI18n()
  const word = t.orgUnits.only.button(name)
  return (
    <PlainButton look="bare" className="unit-only" title={word} aria-label={word} onClick={onPress}>
      {/* A way that turns into one branch, which the set of icons does not have. */}
      <svg className="icon" viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
        <path d="M5.5 5v6a3 3 0 0 0 3 3H18M14 10l4 4-4 4" />
      </svg>
    </PlainButton>
  )
}

interface OnlyWayProps {
  org: string
  tree: UnitTree
  /** The unit that is shown alone; none where it is the org itself, among others. */
  root: string | undefined
  /** Shows a unit above alone, or the whole org for `undefined`. */
  onShow: (unit: string | undefined) => void
  /** Brings back all there is. */
  onWhole: () => void
  /** Whether the org stands among others, which come back too. */
  isAmongOthers: boolean
}

/** The way back, over a tree that shows one part alone: the org and the units above it, each to be pressed, and a button that brings the whole back. */
export function OnlyWay({ org, tree, root, onShow, onWhole, isAmongOthers }: OnlyWayProps) {
  const { t } = useI18n()
  const text = t.orgUnits.only
  const above = root === undefined ? [] : tree.pathOf(root)
  const own = above[above.length - 1]
  return (
    <nav className="unit-way" aria-label={text.way}>
      <span>
        {root === undefined ? <b aria-current="true">{org}</b> : <PlainButton look="bare" onClick={() => onShow(undefined)}>{org}</PlainButton>}
      </span>
      {above.slice(0, -1).map((unit) => (
        <span key={unit.id}>
          <i aria-hidden="true">›</i>
          <PlainButton look="bare" onClick={() => onShow(unit.id)}>{unit.label}</PlainButton>
        </span>
      ))}
      {own && <span>
        <i aria-hidden="true">›</i>
        <b aria-current="true">{own.label}</b>
      </span>}
      <IconButton icon="close" label={isAmongOthers ? text.all : text.whole} onClick={onWhole} />
    </nav>
  )
}
