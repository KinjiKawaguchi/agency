import { lazy, Suspense, useId, useState, type KeyboardEvent } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { askAgain } from '@/shared/lib/loading'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import { Basics } from './Basics'
import { Agents, Delegations, Subteams } from './Members'
import { useTeamDraft, type Editor, type TeamSettingsProps } from './useTeamDraft'
import '@/i18n/areas/teamSettings'
import './teamSettings.css'

const Confirm = lazy(() => askAgain(() => import('@/shared/ui/confirm-dialog')).then(({ ConfirmDialog }) => ({ default: ConfirmDialog })))

function Changes({ editor }: { editor: Editor }) {
  const { locale } = useI18n()
  const { rows, words, undo } = editor
  if (rows.length === 0) return null
  return <details className="team-edits">
    <summary>{words.changes(rows.length)}</summary>
    <ol>{rows.map((row, index) => (
      <li key={index}>
        <span>{row[locale]}{row.needsHardware && <small>{words.hardware}</small>}</span>
        <PlainButton look="ghost" onClick={() => undo(index)}>{words.undo}</PlainButton>
      </li>
    ))}</ol>
  </details>
}

const tabs = ['basics', 'agents'] as const
type Tab = typeof tabs[number]

function Panel({ editor }: { editor: Editor }) {
  const { current: unit, words } = editor
  const [tab, setTab] = useState<Tab>('basics')
  const id = useId()
  if (!unit) return null
  const select = (event: KeyboardEvent) => {
    const { key } = event
    const next = key === 'Home' ? 'basics' : key === 'End' ? 'agents' :
      ['ArrowRight', 'ArrowLeft'].includes(key) ? tab === 'basics' ? 'agents' : 'basics' : undefined
    if (next) {
      event.preventDefault()
      setTab(next)
      document.getElementById(id + next)?.focus()
    }
  }
  return <>
    <div className="team-tabs" role="tablist" aria-label={words.title(printable(unit.label))}>
      {tabs.map((one) => <PlainButton look="bare" key={one} id={id + one} role="tab"
        aria-controls={id} aria-selected={tab === one} tabIndex={tab === one ? 0 : -1}
        onKeyDown={select} onClick={() => setTab(one)}>
        <Icon name={one === 'basics' ? 'settings' : 'agent'} />{words[one]}
      </PlainButton>)}
    </div>
    <div className="team-content" key={tab} id={id} role="tabpanel" aria-labelledby={id + tab}>
      {tab === 'agents' ? <Agents editor={editor} unit={unit} /> : <>
        <Basics editor={editor} unit={unit} />
        <Delegations editor={editor} unit={unit} />
        <Subteams editor={editor} unit={unit} />
      </>}
    </div>
  </>
}

/** The caller owns a single draft for the whole chart. No approval or node request is made here. */
export default function TeamSettings(props: TeamSettingsProps) {
  const editor = useTeamDraft(props)
  const { current, previous, org, words, leave, error, asking, ask, undo } = editor
  const unit = current ?? previous
  const parent = org.units?.find((one) => one.id === unit?.parent)?.label ?? org.label
  const deleted = props.changes.findIndex((edit) => edit.kind === 'deleteEmptyTeam' && edit.id === props.unit)
  const title = words.title(printable(unit?.label ?? props.unit))
  return <article className="team-settings" aria-label={title}>
    <header>
      <IconButton className="team-back" icon="back" label={words.back} onClick={leave} />
      <div><h2>{title}</h2><small>{printable(parent)}</small></div>
      <IconButton icon="close" label={words.close} onClick={leave} />
    </header>
    <Panel editor={editor} />
    {deleted >= 0 && <div className="team-content">
      <PlainButton look="outline" onClick={() => undo(deleted)}>{words.undoDelete}</PlainButton>
    </div>}
    {error && <p role="alert">{error}</p>}
    <Changes editor={editor} />
    {asking && <Suspense fallback={null}>
      <Confirm isOpen title={words.leave} words={{ confirm: words.discard, cancel: words.cancel, pending: words.discard }}
        onConfirm={editor.discard} isPending={false} onClose={() => ask(false)}>{words.leaving}</Confirm>
    </Suspense>}
  </article>
}
