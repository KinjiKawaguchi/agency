import { useEffect, useRef, type FormEventHandler, type ReactNode } from 'react'
import './pluginSheet.css'

interface Props {
  title: string
  onClose: () => void
  onSubmit: FormEventHandler<HTMLFormElement>
  children: ReactNode
}

/** A modal sheet of a unit's plugins: a title and a form, which takes the focus and gives it back to what opened it. */
export function PluginSheet({ title, onClose, onSubmit, children }: Props) {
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
    <dialog ref={dialog} className="plugin-sheet" aria-label={title} onCancel={onClose}>
      <h2>{title}</h2>
      <form onSubmit={onSubmit}>{children}</form>
    </dialog>
  )
}
