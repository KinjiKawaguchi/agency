import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { IconButton } from '@/icons/IconButton'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/unitTasks'

/** A row of the properties: its name and what it says. */
export function Property({ name, children }: { name: string; children: ReactNode }) {
  return (
    <>
      <dt>{name}</dt>
      <dd>{children}</dd>
    </>
  )
}

/** The ways out of a detail: to what it was opened from, where that is not the list beside it, and shut. */
export interface WaysOut {
  back: { label: string; go: () => void } | undefined
  /** What shuts it, said whole: "Close the task". */
  closeLabel: string
  onClose: () => void
}

/** The head of a detail, which stays while the detail scrolls under it. */
export function DetailHead({ back, closeLabel, onClose, reference }: WaysOut & { reference?: string | undefined }) {
  const { t } = useI18n()
  return (
    <header className="ut-detail-head">
      {back === undefined ? null : (
        <PlainButton look="bare" className="ut-back" onClick={back.go}>
          {t.unitTasks.detail.backTo(back.label)}
        </PlainButton>
      )}
      {reference === undefined ? null : <span className="ut-ref">{reference}</span>}
      <IconButton icon="close" label={closeLabel} className="ut-close" onClick={onClose} />
    </header>
  )
}

interface ShellProps {
  ways: WaysOut
  reference: string
  title: string
  properties: ReactNode
  children: ReactNode
}

/** The detail of a task or a project beside the list or the board: its title, its properties, and what happened to it or what is in it. */
export function DetailShell({ ways, reference, title, properties, children }: ShellProps) {
  const { t } = useI18n()
  return (
    <div className="ut-detail">
      <DetailHead {...ways} reference={reference} />
      <div key={reference} className="ut-detail-body">
        <h2>{title}</h2>
        <aside className="ut-detail-props" aria-label={t.unitTasks.detail.properties}>
          <dl>{properties}</dl>
        </aside>
        {children}
      </div>
    </div>
  )
}
