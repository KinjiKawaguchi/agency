import { useId, type ReactNode } from 'react'
import './section.css'

/** A part of a page of the settings: its heading, and the lines under it. */
export function Section({ title, children }: { title: string; children: ReactNode }) {
  const id = useId()
  return (
    <section className="settings-section" aria-labelledby={id}>
      <h3 id={id}>{title}</h3>
      {children}
    </section>
  )
}

/** What opens and folds in its place. Folded, it is still drawn, so that it can fold away, and nobody can reach it. */
export function Fold({ isOpen, children }: { isOpen: boolean; children: ReactNode }) {
  return (
    <div className="settings-fold" data-open={isOpen || undefined} inert={!isOpen} aria-hidden={!isOpen || undefined}>
      <div>{children}</div>
    </div>
  )
}

/** The lines a setting has of its own: they hang from it, on the lines the menu draws for its entries. */
export const Nested = ({ children }: { children: ReactNode }) => <div className="settings-nested">{children}</div>
