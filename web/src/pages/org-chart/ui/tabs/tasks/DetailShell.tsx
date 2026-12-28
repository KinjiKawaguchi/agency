import type { ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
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

interface ShellProps {
  /** Closes the detail: back to the list or the board it was opened from, where it was. */
  onClose: () => void
  /** What the way back is called: the tab. */
  backTo: string
  body: ReactNode
  properties: ReactNode
}

/**
 * The detail of a task or a project, a screen over the list or the board: the text on the left, the properties in a column on the right (under the text when it
 * is narrow), and a way back that names where it goes.
 */
export function DetailShell({ onClose, backTo, body, properties }: ShellProps) {
  const { t } = useI18n()
  return (
    <div className="ut-detail">
      <Button variant="outline" size="sm" className="ut-back" onClick={onClose}>
        {t.unitTasks.detail.backTo(backTo)}
      </Button>
      <div className="ut-detail-grid">
        <div className="ut-detail-body">{body}</div>
        <aside className="ut-detail-props" aria-label={t.unitTasks.detail.properties}>
          <dl>{properties}</dl>
        </aside>
      </div>
    </div>
  )
}
