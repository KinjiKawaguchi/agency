import { useEffect, useRef, type ReactNode, type RefObject } from 'react'
import { AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent, AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle } from './alert-dialog'
import { Spinner } from './spinner'

interface ConfirmDialogProps {
  isOpen: boolean
  onClose: () => void
  /** What is asked, with the name of what it is about: "Remove Alice's phone?" */
  title: string
  /** What happens then, and what cannot be undone. */
  children: ReactNode
  /** The words of the two buttons, and what a screen reader hears while it is carried out. The first says what it does, never "OK". */
  words: { confirm: string; cancel: string; pending: string }
  onConfirm: () => void
  /** While it is carried out: neither button can be pressed, and the dialog stays. */
  isPending: boolean
  /** Why the last try failed: said above the buttons, and the dialog stays so that it can be tried again. */
  problem?: string
  /** Whether everything the question says has been read: until then it can be left, not confirmed. */
  canConfirm?: boolean
  /** What can be chosen with the answer, between what is said and the buttons. */
  choice?: ReactNode
  /** The focus starts on the button that confirms, so that the keys that asked go on: Enter confirms. */
  isConfirmFirst?: boolean
  /** The button that confirms is red, as what it does takes something away; `default` is for a question about something else. */
  look?: 'destructive' | 'default'
  /** A press outside leaves the question, where nothing is lost by leaving it. */
  isLeftOutside?: boolean
}

/** Hears a press outside the box, which the alert dialog itself stays open at. */
function usePressOutside(box: RefObject<HTMLElement | null>, onPress: (() => void) | undefined): void {
  useEffect(() => {
    if (onPress === undefined) return
    const read = (event: MouseEvent): void => {
      if (event.target instanceof Node && box.current !== null && !box.current.contains(event.target)) onPress()
    }
    document.addEventListener('mousedown', read)
    return () => document.removeEventListener('mousedown', read)
  }, [box, onPress])
}

/**
 * Asks before something is removed or stopped. The focus starts on the button that changes nothing, unless the caller says otherwise. The caller closes it when the work is done. It is loaded when it is first opened: `lazy(() => import(…))`.
 */
export function ConfirmDialog({ isOpen, onClose, title, children, words, onConfirm, isPending, problem, canConfirm = true, choice, isConfirmFirst = false, look = 'destructive', isLeftOutside = false }: ConfirmDialogProps) {
  const change = (open: boolean) => {
    if (!open && !isPending) onClose()
  }
  const box = useRef<HTMLDivElement>(null)
  const confirmButton = useRef<HTMLButtonElement>(null)
  usePressOutside(box, isLeftOutside && !isPending ? onClose : undefined)
  return (
    <AlertDialog open={isOpen} onOpenChange={change}>
      <AlertDialogContent ref={box} initialFocus={isConfirmFirst ? confirmButton : undefined}>
        <AlertDialogHeader>
          <AlertDialogTitle>{title}</AlertDialogTitle>
          <AlertDialogDescription render={<div />}>{children}</AlertDialogDescription>
        </AlertDialogHeader>
        {choice}
        {problem === undefined ? null : (
          <p role="alert" className="m-0 text-sm text-destructive-text">
            {problem}
          </p>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel disabled={isPending}>{words.cancel}</AlertDialogCancel>
          <AlertDialogAction ref={confirmButton} variant={look} disabled={isPending || !canConfirm} focusableWhenDisabled={isPending} aria-busy={isPending} onClick={onConfirm}>
            {/* The spinner lies over the word, which keeps its place, so that neither button moves. */}
            {isPending && <Spinner className="absolute" />}
            <span className={isPending ? 'opacity-0' : undefined}>{words.confirm}</span>
          </AlertDialogAction>
        </AlertDialogFooter>
        <span role="status" className="sr-only">
          {isPending ? words.pending : ''}
        </span>
      </AlertDialogContent>
    </AlertDialog>
  )
}
