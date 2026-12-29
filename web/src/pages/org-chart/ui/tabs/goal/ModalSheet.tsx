import { useEffect, useRef, type ReactNode } from 'react'
import './targetSheet.css'

interface Props {
  label: string
  className?: string
  /** Escape was pressed: the dialog stays until its owner takes it away. */
  onCancel: () => void
  children: ReactNode
}

/** A modal dialog over the tab, drawn with the browser's own: it takes the focus while it is there and gives it back to what opened it. */
export function ModalSheet({ label, className, onCancel, children }: Props) {
  const dialog = useRef<HTMLDialogElement>(null)
  // Stryker disable OptionalChaining,ConditionalExpression,ArrayDeclaration: the ref is set when the effect runs; any element that holds the focus is an HTMLElement (the check is for the type); the list of dependencies is empty on purpose
  useEffect(() => {
    const element = dialog.current
    const opener = document.activeElement
    element?.showModal()
    return () => { element?.close(); if (opener instanceof HTMLElement) opener.focus() }
  }, [])
  // Stryker restore OptionalChaining,ConditionalExpression,ArrayDeclaration
  return (
    <dialog ref={dialog} className={className === undefined ? 'target-sheet' : `target-sheet ${className}`} aria-label={label} onCancel={(event) => { event.preventDefault(); onCancel() }}>
      {children}
    </dialog>
  )
}
