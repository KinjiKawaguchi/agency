import { useState, type ReactNode } from 'react'
import { Icon } from '@/icons/Icon'
import { Checkbox } from '@/shared/ui/checkbox'
import { Input } from '@/shared/ui/input'

/** One line of the tree: an org, a team or a person, with the lines under it. */
export interface Branch {
  id: string
  name: string
  /** What stands before the name: an icon, or a face. */
  mark: ReactNode
  isChosen: boolean
  toggle: () => void
  under: readonly Branch[]
}

/** The part of the tree that has the words: a line found by its name keeps all it holds, and a line over one that was found stays to show where that one is. */
export function branchesWith(branches: readonly Branch[], needle: string): readonly Branch[] {
  return branches.flatMap((branch) => {
    if (branch.name.toLowerCase().includes(needle)) return [branch]
    const under = branchesWith(branch.under, needle)
    return under.length === 0 ? [] : [{ ...branch, under }]
  })
}

const Line = ({ branch }: { branch: Branch }) => (
  <li>
    <label className="pick-row">
      <Checkbox checked={branch.isChosen} onChange={branch.toggle} />
      {branch.mark}
      <span className="pick-name">{branch.name}</span>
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
      <div className="inbox-search pick-search">
        <Icon name="search" />
        <Input type="search" value={words} aria-label={search} placeholder={search} autoComplete="off" onChange={(event) => setWords(event.target.value)} />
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
