import type { ReactNode } from 'react'
import { Info } from './info'
import './notice-list.css'

export { NoticeThings, type NoticeThing } from './notice-things'

/** One line for many things. The line is the button, and its card holds the list, with what is true of them all under it (`foot`), in sight while the list scrolls. */
export function NoticeList({ said, label, foot, isTrouble = true, children }: { said: string; label: string; foot?: ReactNode; isTrouble?: boolean; children: ReactNode }) {
  return (
    <Info said={said} label={label} isTrouble={isTrouble} isList>
      <ul className="notice-list">{children}</ul>
      {foot === undefined ? null : <span className="notice-foot">{foot}</span>}
    </Info>
  )
}
