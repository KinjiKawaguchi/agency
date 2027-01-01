import { LaterInfo } from './LaterInfo'
import './ui/notice-list.css'

/**
 * One line for many of which there is no more to say than their names. Its card comes later, for a page that is light without it. The list takes the focus itself, since nothing in it does,
 * so that the keys can scroll it.
 */
export function NoticeNames({ said, label, names }: { said: string; label: string; names: readonly { key: string; name: string }[] }) {
  return (
    <LaterInfo said={said} label={label} isTrouble isList>
      <ul className="notice-list" tabIndex={0} aria-label={said}>
        {names.map(({ key, name }) => <li key={key} className="notice-name">{name}</li>)}
      </ul>
    </LaterInfo>
  )
}
