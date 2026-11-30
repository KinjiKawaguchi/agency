import { useEffect, useRef, type ReactNode } from 'react'
import { useI18n } from '../../i18n'

interface DecideSheetProps {
  children: ReactNode
  onClose: () => void
}

/**
 * The box to decide, opened from the bar over what is being read: a sheet from the bottom of a phone, a card in the middle of a wide screen. Focus moves into it when it opens
 * and goes back to what opened it when it closes; Escape and a press outside close it.
 */
export function DecideSheet({ children, onClose }: DecideSheetProps) {
  const { t } = useI18n()
  const sheet = useRef<HTMLDivElement>(null)
  const opener = useRef<Element | null>(document.activeElement)
  useEffect(() => {
    const first = sheet.current?.querySelector<HTMLElement>('input, textarea, button:not([disabled])')
    first?.focus()
    const back = opener.current
    return () => {
      if (back instanceof HTMLElement) back.focus()
    }
  }, [])
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return
      event.preventDefault()
      onClose()
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [onClose])
  return (
    <div className="inbox-sheet-wrap" onMouseDown={(event) => (event.target === event.currentTarget ? onClose() : undefined)}>
      <div className="inbox-sheet" role="dialog" aria-modal="true" aria-label={t.desk.inbox.bar.sheet} ref={sheet}>
        <div className="inbox-sheet-top">
          <h2>{t.desk.inbox.bar.sheet}</h2>
          <button type="button" className="btn quiet" onClick={onClose}>
            {t.desk.inbox.bar.close}
          </button>
        </div>
        {children}
      </div>
    </div>
  )
}
