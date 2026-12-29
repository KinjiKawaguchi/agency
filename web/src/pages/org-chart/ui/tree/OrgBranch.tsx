import { useId, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { PlainButton } from '@/shared/ui/plain-button'
import './orgBranch.css'
import '@/i18n/areas/orgUnits'

interface Props {
  name: string
  searching: boolean
  folded: boolean
  onToggle: () => void
  children: readonly ReactNode[]
}

/** The organization itself folds the tree. Its state is independent of the units and a search reveals its matches until cleared. */
export function OrgBranch({ name, searching, folded, onToggle, children }: Props) {
  const { t } = useI18n()
  const expanded = searching || !folded
  const id = useId()
  if (children.length === 0) return null
  return (
    <>
      <PlainButton
        look="bare"
        className="org-fold"
        aria-expanded={expanded}
        aria-controls={id}
        aria-label={expanded ? t.orgUnits.fold(name) : t.orgUnits.unfold(name)}
        disabled={searching}
        onClick={onToggle}
      >
        <Icon name="open" />
        <span>{name}</span>
      </PlainButton>
      <div id={id} className="org-branch" inert={!expanded} aria-hidden={!expanded}>
        <div>{children}</div>
      </div>
    </>
  )
}
