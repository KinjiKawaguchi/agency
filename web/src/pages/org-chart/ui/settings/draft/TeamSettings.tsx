import { lazy, Suspense, useId, useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import { useI18n } from '@/i18n'
import { askAgain } from '@/shared/lib/loading'
import { printable } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainPopover } from '@/shared/ui/plain-popover'
import { DraftBar } from '../../edit/DraftBar'
import { Basics } from './Basics'
import { Agents, Delegations, Subteams } from './Members'
import { pickerPosition } from './inputs'
import { SettingsHead, SettingsTabs, type SettingsTab } from './SettingsFrame'
import { useTeamDraft, type Editor, type TeamSettingsProps } from './useTeamDraft'
import '@/i18n/areas/teamSettings'

const DiscardTeamEdits = lazy(() => askAgain(() => import('./DiscardTeamEdits')))

function Changes({ editor, label }: { editor: Editor; label: string }) {
  const { locale } = useI18n()
  const { rows, words, undo, canDiscard, ask } = editor
  const id = useId()
  const [style, setStyle] = useState<CSSProperties>()
  const [open, setOpen] = useState(false)
  return <>
    <PlainButton look="bare" className="team-edit-count" popoverTarget={id} aria-haspopup="dialog" aria-expanded={open}
      onClick={(event) => setStyle(pickerPosition(event.currentTarget.getBoundingClientRect(), true))}>
      <span aria-live="polite">{label}</span>
    </PlainButton>
    <PlainPopover id={id} aria-label={label} className="team-picker team-edits" style={style}
      onToggle={(event) => setOpen(event.newState === 'open')}>
      {open && <>
        <ol>{rows.map((row, index) => (
          <li key={index}>
            <span>{row[locale]}{row.needsHardware && <small>{words.hardware}</small>}</span>
            <PlainButton look="ghost" onClick={() => undo(index)}>{words.undo}</PlainButton>
          </li>
        ))}</ol>
        {canDiscard && <PlainButton look="ghost" onClick={() => { document.getElementById(id)?.hidePopover(); ask(true) }}>{words.discard}</PlainButton>}
      </>}
    </PlainPopover>
  </>
}

function Panel({ editor, tab, setTab }: { editor: Editor; tab: SettingsTab; setTab: (tab: SettingsTab) => void }) {
  const { current: unit, words } = editor
  if (!unit) return null
  return <SettingsTabs title={words.title(printable(editor.previous?.label ?? unit.label))} tab={tab} setTab={setTab}>
    {tab === 'agents' ? <Agents editor={editor} unit={unit} /> : <>
      <Basics editor={editor} unit={unit} />
      <Delegations editor={editor} unit={unit} />
      <Subteams editor={editor} unit={unit} />
    </>}
  </SettingsTabs>
}

/** The caller owns a single draft for the whole chart. No approval or node request is made here. */
export default function TeamSettings(props: TeamSettingsProps) {
  const editor = useTeamDraft(props)
  const { current, previous, org, words, leave, error, asking, ask, undo } = editor
  const [tab, setTab] = useState<SettingsTab>('basics')
  const [asked, setAsked] = useState(0) // stand-in-ok(device): focus requests made from the settings controls
  const panel = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    if (asked > 0) panel.current?.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus()
  }, [asked])
  const whenValid = (next: (() => void) | undefined) => {
    if (!editor.invalidName) return next?.()
    setTab('basics')
    setAsked((count) => count + 1)
  }
  const unit = current ?? previous
  const parent = org.units?.find((one) => one.id === unit?.parent)?.label ?? org.label
  const deleted = props.changes.findIndex((edit) => edit.kind === 'deleteEmptyTeam' && edit.id === props.unit)
  const title = words.title(printable(previous?.label ?? unit?.label ?? props.unit))
  return <article ref={panel} className="team-settings" aria-label={title}>
    <SettingsHead title={title} place={printable(parent)} leave={leave} />
    <Panel editor={{
      ...editor,
      onMember: props.onMember === undefined ? undefined : (member, unit) => whenValid(() => props.onMember?.(member, unit)),
    }} tab={tab} setTab={setTab} />
    {deleted >= 0 && <div className="team-content">
      <PlainButton look="outline" onClick={() => undo(deleted)}>{words.undoDelete}</PlainButton>
    </div>}
    {error && <p role="alert">{error}</p>}
    <DraftBar count={editor.rows.length} check={props.onCheck === undefined ? undefined : () => whenValid(props.onCheck)} countControl={(label) => <Changes editor={editor} label={label} />} />
    {asking && <Suspense fallback={null}>
      <DiscardTeamEdits keep={() => ask(false)} discard={editor.discard} />
    </Suspense>}
  </article>
}
