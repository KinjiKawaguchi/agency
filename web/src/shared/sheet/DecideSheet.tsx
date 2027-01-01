import { useEffect, useRef, type ReactNode } from 'react'
import { useI18n } from '@/i18n'
import { PlainButton } from '../ui/plain-button'
import './sheet.css'

interface DecideSheetProps {
  children: ReactNode
  onClose: () => void
  /** What the sheet is called, and the heading it carries; the box to decide by default. */
  title?: string
  /** Whether the sheet draws its own "Close" at the top; a sheet whose content carries the close icon says no. */
  hasCloseWord?: boolean
}

/**
 * The box to decide, opened from the bar over what is being read: a sheet from the bottom of a phone, a card in the middle of a wide screen. Focus moves into it when it opens
 * (on the control marked `data-autofocus`, else the first one) and goes back to what opened it when it closes; Escape and a press outside close it.
 */
export function DecideSheet({ children, onClose, title, hasCloseWord = true }: DecideSheetProps) {
  const { t } = useI18n()
  const heading = title ?? t.desk.inbox.bar.sheet
  const sheet = useRef<HTMLDivElement>(null)
  const opener = useRef<Element | null>(document.activeElement)
  useEffect(() => {
    // A sheet whose first control is not the one to press names the one that is (`data-autofocus`): the confirmation puts the focus on "Sign and send", not on "Close".
    const wanted = sheet.current?.querySelector<HTMLElement>('[data-autofocus]') ?? sheet.current?.querySelector<HTMLElement>('input, textarea, button:not([disabled])')
    wanted?.focus()
    const back = opener.current
    return () => {
      if (back instanceof HTMLElement) back.focus()
    }
  }, [])
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Tab') {
        // The sheet is modal: Tab goes round its controls, and does not leave it for the page behind.
        const controls = [...(sheet.current?.querySelectorAll<HTMLElement>('input:not([disabled]), textarea:not([disabled]), button:not([disabled]), select:not([disabled])') ?? [] /* stand-in-ok(routing): the controls to go round; none when the sheet is not there */)]
        const first = controls[0]
        const last = controls.at(-1)
        if (first === undefined || last === undefined) return
        if (!sheet.current?.contains(document.activeElement)) {
          event.preventDefault()
          first.focus()
        } else if (event.shiftKey && document.activeElement === first) {
          event.preventDefault()
          last.focus()
        } else if (!event.shiftKey && document.activeElement === last) {
          event.preventDefault()
          first.focus()
        }
        return
      }
      if (event.key !== 'Escape') return
      event.preventDefault()
      onClose()
    }
    document.addEventListener('keydown', onKeyDown)
    return () => document.removeEventListener('keydown', onKeyDown)
  }, [onClose])
  return (
    <div className="inbox-sheet-wrap" onMouseDown={(event) => (event.target === event.currentTarget ? onClose() : undefined)}>
      <div className="inbox-sheet" role="dialog" aria-modal="true" aria-label={heading} ref={sheet}>
        <div className="inbox-sheet-top">
          <h2>{heading}</h2>
          {hasCloseWord ? (
            <PlainButton look="outline" className="min-h-9" onClick={onClose}>
              {t.desk.inbox.bar.close}
            </PlainButton>
          ) : null}
        </div>
        {children}
      </div>
    </div>
  )
}
