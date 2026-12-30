import { useEffect, useRef, useState, type ReactNode } from 'react'
import { useApi } from '@/api/context'
import { aboutQuery } from '@/api/queries'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { isNativeApp, withNode, withoutNode, withSelfLabel, type ListedNode } from '@/nodes/homeNodes'
import { useHomeNodes } from '@/nodes/useHomeNodes'
import { useRead } from '@/reading/useRead'
import { OnDemandPart, whenIdle } from '@/shared/lib/loading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { Badge } from '@/shared/ui/badge'
import { Button } from '@/shared/ui/button'
import { Info } from '@/shared/ui/info'
import { Item, ItemActions, ItemContent, ItemDescription, ItemTitle } from '@/shared/ui/item'
import { MovingRows } from '../parts/MovingRows'
import { Fold, Section } from '../parts/Section'
import type { AddNodeFormProps } from './AddNodeForm'
import { addNodeForm, nodeNameForm, warmForms } from './forms'
import './node.css'
import '@/i18n/areas/settingsNode'

const NONE: readonly ListedNode[] = []
const originOf = (node: ListedNode): string => node.origin

/** The room of a form with so many fields: a label and a box for each, and the buttons. */
const formShape = (fields: number): ReactNode => (
  <Loading>
    <div className="settings-node-form">
      {Array.from({ length: fields }, (_, at) => (
        <div key={at} className="settings-node-field">
          <Skeleton kind="short" />
          <Skeleton kind="box" />
        </div>
      ))}
      <Skeleton kind="box" />
    </div>
  </Loading>
)

/** The version the node says it runs; a bar while it is read. */
function Version({ hasAddress }: { hasAddress: boolean }): ReactNode {
  const text = useI18n().t.settingsNode
  const about = useRead(aboutQuery(useApi()))
  if (about.status === 'complete') return <span>{hasAddress ? ' · ' : null}v{about.value.node}</span>
  return about.status === 'unreadable' ? <span>{hasAddress ? ' ' : null}{text.versionUnread}</span> : <Skeleton kind="short" />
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
            <Version hasAddress={name !== undefined} />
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
          {isNaming ? (
            <OnDemandPart source={nodeNameForm} shape={formShape(1)}>
              {(NodeNameForm) => <NodeNameForm name={name} onSave={onRename} onDone={done} />}
            </OnDemandPart>
          ) : null}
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
  )
}

/** The button that opens the form for one more home node, and that form in its place. */
function AddNode(form: Omit<AddNodeFormProps, 'onDone'>) {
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
      <Fold isOpen={isAdding}>
        {isAdding ? (
          <OnDemandPart source={addNodeForm} shape={formShape(2)}>
            {(AddNodeForm) => <AddNodeForm {...form} onDone={done} />}
          </OnDemandPart>
        ) : null}
      </Fold>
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
  useEffect(() => (isInApp ? undefined : whenIdle(warmForms)), [isInApp])
  return (
    <Section>
      <MovingRows
        label={t.devices.homeNodeTitle}
        before={<OwnNode name={nodes.self} onRename={isInApp ? undefined : (name) => change((current) => withSelfLabel(current, name))} />}
        items={isInApp ? NONE : listed}
        keyOf={originOf}
      >
        {(node) => <OtherNode node={node} onRemove={() => change((current) => withoutNode(current, node.origin))} />}
      </MovingRows>
      {isInApp ? null : (
        <AddNode
          nodes={nodes}
          listed={listed}
          onAdd={(name, origin) => change((current) => withNode(current, name, origin, window.location.origin))}
        />
      )}
    </Section>
  )
}
