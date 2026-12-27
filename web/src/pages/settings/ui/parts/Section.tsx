import { useId, type ReactNode } from 'react'
import { Icon } from '@/icons/Icon'
import type { IconName } from '@/icons/names'
import './section.css'

/** A part of a page of the settings: its heading, and the lines under it. The first of a page has none where the page's own name says what it is. Every heading has an icon before its words. */
export function Section({ title, icon, children }: { children: ReactNode } & ({ title: string; icon: IconName } | { title?: never; icon?: never })) {
  const id = useId()
  return (
    <section className="settings-section" aria-labelledby={title === undefined ? undefined : id}>
      {title === undefined ? null : (
        <h3 id={id}>
          <Icon name={icon} />
          {title}
        </h3>
      )}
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

/** One of the nested lines that has more under it than its own words: the line it hangs from meets its first line. */
export const Branch = ({ children }: { children: ReactNode }) => <div className="settings-branch">{children}</div>
