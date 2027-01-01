import { useState, type ReactNode } from 'react'
import { Fold } from './fold'
import { Info } from './info'
import './notice-list.css'

/** One of the many that a line stands for: its name, and why it is among them. */
export interface NoticeThing {
  key: string
  name: string
  why: ReactNode
}

function Thing({ name, why }: NoticeThing) {
  const [isOpen, setOpen] = useState(false)
  return (
    <li>
      <button type="button" className="notice-thing" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
        <span>{name}</span>
        <span className="notice-turn" aria-hidden="true" />
      </button>
      <Fold isOpen={isOpen}>
        <div className="notice-why">{why}</div>
      </Fold>
    </li>
  )
}

export const NoticeThings = ({ things }: { things: readonly NoticeThing[] }) => <>{things.map((thing) => <Thing {...thing} key={thing.key} />)}</>

/** One line for many things. The line is the button, and its card holds the list. */
export function NoticeList({ said, label, children }: { said: string; label: string; children: ReactNode }) {
  return (
    <Info said={said} label={label} isTrouble isList>
      <ul className="notice-list">{children}</ul>
    </Info>
  )
}
