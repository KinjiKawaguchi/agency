import '../../../i18n/areas/pagePlaces'
import { useEffect, useRef, type ReactNode } from 'react'
import { useI18n } from '../../../i18n'
import { IconButton } from '../../../icons/IconButton'

interface DecideMenuProps {
  id: string
  /** Whether the request asks a question: the button is Reply, not Decide. */
  isQuestion: boolean
  isOpen: boolean
  onOpenChange: (isOpen: boolean) => void
  /** Whether Escape is another's: while a place is picked in the page, Escape ends the pick and leaves the menu open. */
  isEscapeTaken: boolean
  /** What the menu holds: the box to decide, or who decides when the viewer does not. */
  children: ReactNode
}

/**
 * Decide in the header over a request's page: a button with the check, and the menu it opens under it (a sheet at the foot of a phone's screen). The menu is the app's own; it holds the box to
 * decide as it is everywhere, so what is signed and how is the box's. A press outside the menu or Escape closes it (but an Escape that ends a pick in the page).
 */
export function DecideMenu({ id, isQuestion, isOpen, onOpenChange, isEscapeTaken, children }: DecideMenuProps) {
  const { t } = useI18n()
  const words = t.pagePlaces
  const label = isQuestion ? words.replyMenu : words.decideMenu
  const wrap = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!isOpen) return
    const onPress = (event: PointerEvent): void => {
      if (event.target instanceof Node && wrap.current?.contains(event.target) !== true) onOpenChange(false)
    }
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === 'Escape' && !isEscapeTaken) onOpenChange(false)
    }
    document.addEventListener('pointerdown', onPress)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('pointerdown', onPress)
      document.removeEventListener('keydown', onKey)
    }
  }, [isOpen, onOpenChange, isEscapeTaken])
  return (
    <div className="page-decide" ref={wrap}>
      <IconButton icon="check" className="page-icon is-main" label={label} aria-haspopup="dialog" aria-expanded={isOpen} aria-controls={id} onClick={() => onOpenChange(!isOpen)} />
      {isOpen ? (
        <section id={id} className="page-decide-menu" role="dialog" aria-label={label}>
          {children}
        </section>
      ) : null}
    </div>
  )
}
