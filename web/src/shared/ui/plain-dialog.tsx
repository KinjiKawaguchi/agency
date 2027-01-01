import { useEffect, useId, useRef, type ReactNode } from "react"
import { cn } from "./plain-cn"

/** The box, the shade behind it and the way it comes, as alert-dialog.tsx draws them. A browser holds the two together: e2e/dialog-looks.spec.ts. */
const LOOK =
  "fixed inset-0 m-auto box-border h-fit max-h-[calc(100dvh-2rem)] w-[calc(100%-2rem)] gap-6 overflow-y-auto overscroll-contain rounded-xl border-0 bg-background p-6 text-foreground shadow-(--shadow-float) outline-none open:grid transition-[opacity,scale] duration-(--time-change) ease-(--ease-move) starting:opacity-0 motion-safe:starting:scale-95 backdrop:bg-(--backdrop) backdrop:transition-opacity backdrop:duration-(--time-change) starting:backdrop:opacity-0"

const SIZES = {
  /** As wide as the common dialog, but on a phone it takes the width there is: what stands in it is a form. */
  default: "max-w-none sm:max-w-lg",
  /** For a form with two columns. */
  wide: "max-w-none sm:max-w-160",
}

interface PlainDialogProps {
  /** The heading, which is also the name a screen reader says. */
  title: string
  size?: keyof typeof SIZES
  /** What stands at the end of the heading, such as the button to close. */
  end?: ReactNode
  /** Escape was pressed. The dialog stays until its owner takes it away, so one that cannot be left now does nothing here. */
  onLeave: () => void
  children: ReactNode
}

/**
 * The dialog (alert-dialog.tsx) for a part that must stay light: the same look over the browser's own dialog, with neither Base UI nor the cn package. Take this one where the common
 * one would weigh too much, as in a form that is fetched when it is opened, and the common one everywhere else. There is no third.
 *
 * It is open while it is drawn. What is behind it cannot be reached, a press beside it does nothing, and the focus goes back to what opened it.
 */
function PlainDialog({ title, size = "default", end, onLeave, children }: PlainDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null)
  const name = useId()
  // Stryker disable OptionalChaining,ConditionalExpression,ArrayDeclaration: the ref is set when the effect runs; any element that holds the focus is an HTMLElement (the check is for the type); the list of dependencies is empty on purpose
  useEffect(() => {
    const element = dialog.current
    const opener = document.activeElement
    element?.showModal()
    return () => {
      element?.close()
      if (opener instanceof HTMLElement) opener.focus()
    }
  }, [])
  // Stryker restore OptionalChaining,ConditionalExpression,ArrayDeclaration
  return (
    <dialog
      ref={dialog}
      data-slot="plain-dialog"
      data-size={size}
      aria-labelledby={name}
      className={cn(LOOK, SIZES[size])}
      onCancel={(event) => {
        event.preventDefault()
        onLeave()
      }}
      // A browser closes a dialog by itself at a second Escape in a row, whatever was said to the first. It is shown again while its owner keeps it.
      onClose={({ currentTarget }) => {
        if (currentTarget.isConnected && !currentTarget.open) currentTarget.showModal()
      }}
    >
      <div className="flex items-center justify-between gap-2">
        <h2 id={name} className="min-w-0 text-lg font-semibold wrap-anywhere">
          {title}
        </h2>
        {end}
      </div>
      {children}
    </dialog>
  )
}

export { PlainDialog }
