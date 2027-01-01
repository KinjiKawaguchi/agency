import { useState, type ReactNode } from 'react'
import { Fold } from './fold'
import { Info } from './info'
import './notice-list.css'

/** One of the many that a line stands for: its name, and why it is among them. */
export interface NoticeThing {
  key: string
  name: string
  /** What stands at the end of its row, such as since when. */
  at?: string | undefined
  why: ReactNode
}

function Thing({ name, at, why }: NoticeThing) {
  const [isOpen, setOpen] = useState(false)
  return (
    <li>
      <button type="button" className="notice-thing" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
        <span>{name}</span>
        {at === undefined ? null : <span className="notice-at">{at}</span>}
        <span className="notice-turn" aria-hidden="true" />
      </button>
      <Fold isOpen={isOpen}>
        <div className="notice-why">{why}</div>
      </Fold>
    </li>
  )
}

export const NoticeThings = ({ things }: { things: readonly NoticeThing[] }) => <>{things.map((thing) => <Thing {...thing} key={thing.key} />)}</>

/** One line for many things. The line is the button, and its card holds the list, with what is true of them all under it (`foot`), in sight while the list scrolls. */
export function NoticeList({ said, label, foot, isTrouble = true, children }: { said: string; label: string; foot?: ReactNode; isTrouble?: boolean; children: ReactNode }) {
  return (
    <Info said={said} label={label} isTrouble={isTrouble} isList>
      <ul className="notice-list">{children}</ul>
      {foot === undefined ? null : <span className="notice-foot">{foot}</span>}
    </Info>
  )
}
