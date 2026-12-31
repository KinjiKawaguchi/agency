import { useState, type ReactNode } from 'react'
import { Icon } from '@/icons/Icon'
import { Checkbox } from '@/shared/ui/checkbox'
import { PlainInput } from '@/shared/ui/plain-input'
import './pick-tree.css'

/** One line of the tree: an org, a team, a person or an agent, with the lines under it. */
export interface Branch {
  id: string
  name: string
  /** The units that hold nothing but this one, from the top, said before its name. */
  above?: readonly string[]
  /** What stands before the name: an icon, or a face. */
  mark: ReactNode
  isChosen: boolean
  /** Some of what is under it is chosen and not all of it. */
  isPartly?: boolean
  toggle: () => void
  under: readonly Branch[]
}

/** The part of the tree that has the words: a line found by its name keeps all it holds, and a line over one that was found stays to show where that one is. */
export function branchesWith(branches: readonly Branch[], needle: string): readonly Branch[] {
  return branches.flatMap((branch) => {
    if ([...(branch.above ?? [] /* stand-in-ok(optional): a line that joins no unit is found by its own name */), branch.name].some((name) => name.toLowerCase().includes(needle))) return [branch]
    const under = branchesWith(branch.under, needle)
    return under.length === 0 ? [] : [{ ...branch, under }]
  })
}

/** A way longer than one unit keeps its first and says that there is more. */
const aboveOf = (above: readonly string[]): string => (above.length > 1 ? [above[0], '\u2026'] : above).join(' \u203a ')

const Line = ({ branch }: { branch: Branch }) => (
  <li>
    <label className="pick-row">
      <Checkbox
        checked={branch.isChosen}
        ref={(box) => {
          if (box !== null) box.indeterminate = branch.isPartly === true
        }}
        onChange={branch.toggle}
      />
      {branch.mark}
      <span className="pick-name">
        {branch.above === undefined || branch.above.length === 0 ? null : <span className="pick-above">{`${aboveOf(branch.above)} \u203a `}</span>}
        {branch.name}
      </span>
    </label>
    {branch.under.length === 0 ? null : (
      <ul>
        {branch.under.map((one) => (
          <Line key={one.id} branch={one} />
        ))}
      </ul>
    )}
  </li>
)

/** A tree to choose any number of lines from, with a search over it. */
export function PickTree({ branches, label, search, none }: { branches: readonly Branch[]; label: string; search: string; none: string }) {
  // stand-in-ok(device): the words typed in the search of the tree
  const [words, setWords] = useState('')
  const shown = branchesWith(branches, words.trim().toLowerCase())
  return (
    <>
      <div className="pick-search">
        <Icon name="search" />
        <PlainInput type="search" value={words} aria-label={search} placeholder={search} autoComplete="off" onChange={(event) => setWords(event.target.value)} />
      </div>
      {shown.length === 0 ? (
        <p className="pick-none" role="status">
          {none}
        </p>
      ) : (
        <ul className="pick" aria-label={label}>
          {shown.map((branch) => (
            <Line key={branch.id} branch={branch} />
          ))}
        </ul>
      )}
    </>
  )
}
