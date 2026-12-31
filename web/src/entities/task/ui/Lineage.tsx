import { useState } from 'react'
import { useI18n } from '@/i18n'
import { Face } from '@/entities/person/@x/task'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import { ProgressRing } from '@/shared/ui/progress-ring'
import { pathTo, type LineageNode } from '../model/lineage'
import { PriorityIcon, StateIcon } from './icons'
import '@/shared/ui/theme.css'
import '@/shared/ui/lineage.css'
import '@/i18n/areas/unitTasks'

interface LineageProps {
  nodes: readonly LineageNode[]
  /** The task that is open beside the tree, by its reference. */
  opened?: string | undefined
  /** Opens the task that is pressed; `undefined` when the open one is pressed again. Without it a press only shows the task's whole title and what it is a part of. */
  open?: ((node: LineageNode | undefined) => void) | undefined
}

interface RowProps {
  node: LineageNode
  path: readonly string[]
  choose: (node: LineageNode | undefined) => void
}

function Row({ node, path, choose }: RowProps) {
  const { t, fmt } = useI18n()
  const text = t.unitTasks.row
  const isChosen = path.at(-1) === node.ref
  return (
    <li data-own={node.isOwn || undefined} data-on={path.includes(node.ref) || undefined} data-chosen={isChosen || undefined}>
      <div className="lineage-row">
        {node.state === undefined ? <span className="lineage-blank" /> : <StateIcon state={node.state} />}
        <PlainButton look="bare" className="lineage-title" aria-expanded={isChosen} onClick={() => choose(isChosen ? undefined : node)}>
          {isChosen ? <small>{printable(node.ref)}</small> : null}
          {node.title}
        </PlainButton>
        {node.isBlocked ? <span className="lineage-blocked">{text.blocked}</span> : null}
        {node.progress === undefined ? null : <ProgressRing {...node.progress} label={text.under(fmt.integer(node.progress.done), fmt.integer(node.progress.total))} />}
        {/* What the board says nothing of has no mark of having none. */}
        {node.state === undefined ? null : <PriorityIcon priority={node.priority} isFromParent={node.isFromParent} />}
        {node.holder === undefined ? null : (
          <span className="lineage-holder">
            {node.holder.kind === undefined ? <span aria-hidden="true">{node.holder.label}</span> : <Face label={node.holder.label} kind={node.holder.kind} size="xs" title={text.heldBy(node.holder.label)} />}
            <span className="sr-only">{text.heldBy(node.holder.label)}</span>
          </span>
        )}
      </div>
      {node.under.length === 0 ? null : (
        <ul>
          {node.under.map((one) => (
            <Row key={one.ref} node={one} path={path} choose={choose} />
          ))}
        </ul>
      )}
    </li>
  )
}

/** Tasks as a tree, each under what it is a part of: those the tree is about in bold, what they are a part of faint. It knows nothing of the page it stands on. */
export function Lineage({ nodes, opened, open }: LineageProps) {
  const [chosen, setChosen] = useState<string | undefined>(undefined)
  const at = open === undefined ? chosen : opened
  const choose = open ?? ((node: LineageNode | undefined) => setChosen(node?.ref))
  const path = at === undefined ? [] : pathTo(nodes, at)
  return (
    <ul className="lineage">
      {nodes.map((node) => (
        <Row key={node.ref} node={node} path={path} choose={choose} />
      ))}
    </ul>
  )
}
