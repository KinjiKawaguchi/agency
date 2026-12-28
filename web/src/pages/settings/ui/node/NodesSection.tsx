import { useRef, useState, type ReactNode } from 'react'
import { useApi } from '@/api/context'
import { aboutQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { isNativeApp, withNode, withoutNode, withSelfLabel, type ListedNode } from '@/nodes/homeNodes'
import { useHomeNodes } from '@/nodes/useHomeNodes'
import { useRead } from '@/reading/useRead'
import { Skeleton } from '@/shared/Skeleton'
import { Badge } from '@/shared/ui/badge'
import { Button } from '@/shared/ui/button'
import { Info } from '@/shared/ui/info'
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from '@/shared/ui/item'
import { Fold, Section } from '../parts/Section'
import { AddNodeForm } from './AddNodeForm'
import { NodeNameForm } from './NodeNameForm'
import './node.css'
import '@/i18n/areas/settingsNode'

/** The version the node says it runs; a bar while it is read. */
function Version(): ReactNode {
  const text = useI18n().t.settingsNode
  const about = useRead(aboutQuery(useApi()))
  if (about.status === 'complete') return `v${about.value.node}`
  return about.status === 'unreadable' ? text.versionUnread : <Skeleton kind="short" />
}

/** The home node this page is from, by the name this browser gave it or by its address. */
function OwnNode({ name, onRename }: { name: string | undefined; onRename: ((name: string) => void) | undefined }) {
  const text = useI18n().t.settingsNode
  const [isNaming, setNaming] = useState(false)
  const pencil = useRef<HTMLButtonElement>(null)
  const { host } = window.location
  const done = () => {
    setNaming(false)
    pencil.current?.focus()
  }
  return (
    <li>
      <Item>
        <ItemContent>
          <ItemTitle>
            {name ?? host}
            <Badge variant="secondary">{text.inUse}</Badge>
          </ItemTitle>
          <ItemDescription className="settings-node-facts">
            {name === undefined ? null : <span>{host}</span>}
            <span>
              <Version />
            </span>
          </ItemDescription>
        </ItemContent>
        {onRename === undefined ? null : (
          <ItemActions>
            <Button ref={pencil} variant="ghost" size="icon" aria-label={text.rename} aria-expanded={isNaming} onClick={() => setNaming(!isNaming)}>
              <Icon name="edit" />
            </Button>
          </ItemActions>
        )}
      </Item>
      {onRename === undefined ? null : (
        <Fold isOpen={isNaming}>
          {isNaming ? <NodeNameForm name={name} onSave={onRename} onDone={done} /> : null}
        </Fold>
      )}
    </li>
  )
}

/** Another home node: a link to its own page, with its own sign-in and its own key. This page never reads from it. */
function OtherNode({ node, onRemove }: { node: ListedNode; onRemove: () => void }) {
  const text = useI18n().t.settingsNode
  const { host } = new URL(node.origin)
  return (
    <li>
      <Item>
        <ItemContent>
          <ItemTitle>
            <a className="settings-node-link" href={node.origin} rel="noopener noreferrer">
              {node.label}
            </a>
            {node.isFromNode ? (
              <>
                <Badge variant="secondary">{text.fromNode}</Badge>
                <Info label={text.whyKeptTitle(node.label)}>{text.whyKept}</Info>
              </>
            ) : null}
          </ItemTitle>
          {node.label === host ? null : <ItemDescription>{host}</ItemDescription>}
        </ItemContent>
        {node.isFromNode ? null : (
          <ItemActions>
            <Button variant="outline" size="sm" aria-label={text.removeNamed(node.label)} onClick={onRemove}>
              {text.remove}
            </Button>
          </ItemActions>
        )}
      </Item>
    </li>
  )
}

/** The button that opens the form for one more home node, and that form in its place. */
function AddNode({ onAdd }: { onAdd: (name: string, origin: string) => void }) {
  const text = useI18n().t.settingsNode
  const [isAdding, setAdding] = useState(false)
  const button = useRef<HTMLButtonElement>(null)
  const done = () => {
    setAdding(false)
    // The button can be reached again only once it is drawn as open.
    requestAnimationFrame(() => button.current?.focus())
  }
  return (
    <>
      <Fold isOpen={!isAdding}>
        <div className="settings-node-add">
          <Button ref={button} variant="outline" onClick={() => setAdding(true)}>
            {text.add}
          </Button>
          <Info label={text.addAbout}>{text.addWhat}</Info>
        </div>
      </Fold>
      <Fold isOpen={isAdding}>{isAdding ? <AddNodeForm onAdd={onAdd} onDone={done} /> : null}</Fold>
    </>
  )
}

/**
 * The home nodes of the owner's accounts: the one this page is from, and the others as links. In the iPhone app the app's own switcher keeps the list, so only
 * the node itself is shown.
 */
export function NodesSection() {
  const { t } = useI18n()
  const { nodes, listed, change } = useHomeNodes()
  const isInApp = isNativeApp()
  return (
    <Section>
      <ul className="settings-rows" aria-label={t.devices.homeNodeTitle}>
        <OwnNode name={nodes.self} onRename={isInApp ? undefined : (name) => change((current) => withSelfLabel(current, name))} />
        {isInApp ? null : listed.map((node) => <OtherNode key={node.origin} node={node} onRemove={() => change((current) => withoutNode(current, node.origin))} />)}
      </ul>
      {isInApp ? null : <AddNode onAdd={(name, origin) => change((current) => withNode(current, name, origin, window.location.origin))} />}
    </Section>
  )
}
