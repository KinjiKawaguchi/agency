import { useId, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { PlainButton } from '@/shared/ui/plain-button'
import './orgBranch.css'
import '@/i18n/areas/orgUnits'

interface Props {
  edit?: import('./Editable').RowEditor | undefined
  name: string
  searching: boolean
  folded: boolean
  onToggle: () => void
  /** What the row says of a change at the top. */
  pending?: string | undefined
  /** Whether the settings of the organization are open. */
  isOpen: boolean
  onOpen: () => void
  children: readonly ReactNode[]
}

/** The organization itself: its arrow folds the tree, its name opens its settings. The fold is independent of the units, and a search reveals its matches until cleared. */
export function OrgBranch({ edit, name, searching, folded, onToggle, pending, isOpen, onOpen, children }: Props) {
  const { t } = useI18n()
  const expanded = searching || !folded
  const id = useId()
  if (children.length === 0 && (!edit || searching)) return null
  const row = (
    <div className="org-row">
      <IconButton icon="open" className="unit-fold" aria-expanded={expanded} aria-controls={id}
        label={expanded ? t.orgUnits.fold(name) : t.orgUnits.unfold(name)} disabled={searching} onClick={onToggle} />
      <PlainButton look="bare" className="unit-node" title={name} aria-description={pending} aria-current={isOpen ? 'true' : undefined} onClick={onOpen}>
        <span className="unit-name">{name}</span>
        {pending && <small className="chart-mark" aria-hidden="true">{pending}</small>}
      </PlainButton>
    </div>
  )
  return (
    <>
      {edit ? edit.root(row) : row}
      <div id={id} className="org-branch" inert={!expanded} aria-hidden={!expanded}>
        <div>{children}{edit?.end()}</div>
      </div>
    </>
  )
}
