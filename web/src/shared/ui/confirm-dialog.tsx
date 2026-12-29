import type { ReactNode } from 'react'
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
}

/**
 * Asks before something is removed or stopped. The focus starts on the button that changes nothing. The caller closes it when the work is done. It is loaded when it is first opened: `lazy(() => import(…))`.
 */
export function ConfirmDialog({ isOpen, onClose, title, children, words, onConfirm, isPending, problem, canConfirm = true }: ConfirmDialogProps) {
  const change = (open: boolean) => {
    if (!open && !isPending) onClose()
  }
  return (
    <AlertDialog open={isOpen} onOpenChange={change}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{title}</AlertDialogTitle>
          <AlertDialogDescription render={<div />}>{children}</AlertDialogDescription>
        </AlertDialogHeader>
        {problem === undefined ? null : (
          <p role="alert" className="m-0 text-sm text-destructive-text">
            {problem}
          </p>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel disabled={isPending}>{words.cancel}</AlertDialogCancel>
          <AlertDialogAction variant="destructive" disabled={isPending || !canConfirm} focusableWhenDisabled={isPending} aria-busy={isPending} onClick={onConfirm}>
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
