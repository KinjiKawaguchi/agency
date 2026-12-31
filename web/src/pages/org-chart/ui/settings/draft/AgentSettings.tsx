import { useId, useLayoutEffect, useRef, useState, type CSSProperties } from 'react'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import { draftOrg, type OrgChange } from '../../../model/draft'
import { Part } from '@/shared/Part'
import { PartAbout } from '@/shared/PartAbout'
import { printable, printableText } from '@/shared/printable'
import { PlainButton } from '@/shared/ui/plain-button'
import { PlainInput } from '@/shared/ui/plain-input'
import { PlainPopover } from '@/shared/ui/plain-popover'
import { pickerPosition, useGuard, validName } from './inputs'
import type { TeamSettingsProps } from './useTeamDraft'
import '@/i18n/areas/teamSettings'
import './agentSettings.css'

export type AgentSettingsProps = Omit<TeamSettingsProps, 'unit' | 'onClose'> & { agent: string }

function Fixed({ title, value }: { title: string; value: string | undefined }) {
  const { t: { teamSettings: words } } = useI18n()
  return (
    <div>
      <dt>{title}<PartAbout title={title}>{words.appRequired}</PartAbout></dt>
      <dd>{value === undefined ? words.local : value === '' ? words.unset : printableText(value)}</dd>
    </div>
  )
}

interface JobProps {
  current: string | undefined
  changed: boolean
  save: (job: string | undefined) => void
  undo: () => void
}

/** Only a printable line, or a deliberate clear, can enter the shared draft. */
function Job({ current, changed, save, undo }: JobProps) {
  const { t: { teamSettings: words } } = useI18n()
  const [input, setInput] = useState<string>()
  const [style, position] = useState<CSSProperties>()
  const trigger = useRef<HTMLButtonElement>(null)
  const popup = useRef<HTMLDivElement>(null)
  const restore = useRef(false)
  const error = useId()
  const invalid = input !== undefined && input !== '' && !validName(input)
  const initial = current ?? '' // stand-in-ok(optional): a blank input removes the optional job from the definition
  useGuard(input !== undefined && input !== initial)
  const isOpen = input !== undefined
  useLayoutEffect(() => {
    if (isOpen) {
      popup.current?.showPopover()
      popup.current?.querySelector('input')?.focus()
    } else if (restore.current) trigger.current?.focus()
    restore.current = false
  }, [isOpen])
  const finish = (cancel: boolean, keyboard: boolean) => {
    if (input === undefined || (!cancel && invalid)) return
    const job = input === '' ? undefined : input.trim()
    if (!cancel && input !== initial && job !== current) save(job)
    restore.current = keyboard
    setInput(undefined)
  }
  return <div>
      <dt>{words.agent.job}</dt>
      <dd>
        <PlainButton ref={trigger} look="bare" className="agent-job" aria-label={words.agent.edit}
          aria-haspopup="dialog" aria-expanded={isOpen}
          onClick={(event) => { position(pickerPosition(event.currentTarget.getBoundingClientRect())); setInput(initial) }}>
          <span>{current === undefined ? words.local : printable(current)}</span><Icon name="edit" />
        </PlainButton>
        {isOpen && <PlainPopover ref={popup} popover="manual" className="agent-job-editor" style={style} aria-label={words.agent.job}>
          <PlainInput aria-label={words.agent.job} value={input} onChange={(event) => setInput(event.target.value)}
            aria-invalid={invalid} aria-describedby={invalid ? error : undefined} onBlur={() => finish(false, false)}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing || (event.key !== 'Escape' && event.key !== 'Enter')) return
              event.preventDefault()
              event.stopPropagation()
              finish(event.key === 'Escape', true)
            }} />
          {invalid && <span id={error} role="alert">{words.invalid}</span>}
        </PlainPopover>}
        {changed && !isOpen && <><small>{words.changed}</small><IconButton icon="undo" label={words.undo} onClick={undo} /></>}
      </dd>
    </div>
}

/** Replace just this agent's job. A job given when adding an agent is also a value to return to. */
function jobField({ agent, base, changes, facts, at, onChange }: AgentSettingsProps): JobProps | undefined {
  const without = changes.filter((one) => one.kind !== 'setAgentJob' || one.id !== agent)
  const original = draftOrg(base, without, at, facts).definition.agents?.find((one) => one.id === agent)
  if (!original) return undefined
  const current = draftOrg(base, changes, at, facts).definition.agents?.find((one) => one.id === agent)?.job
  const undo = () => onChange(without)
  const save = (job: string | undefined) => {
    if (job === original.job) return undo()
    const next: OrgChange = { kind: 'setAgentJob', id: agent, ...(job === undefined ? {} : { job }) }
    const last = changes.findLastIndex((one) => one.kind === 'setAgentJob' && one.id === agent)
    onChange(last < 0 ? [...changes, next] : changes.map((one, index) => index === last ? next : one))
  }
  return { current, changed: current !== original.job, save, undo }
}

/** The chart owns all edits. No choice of how to run an agent or what to tell it is sent from here. */
export default function AgentSettings(props: AgentSettingsProps) {
  const { t: { teamSettings: { agent: words } } } = useI18n()
  const job = jobField(props)
  const signed = props.base.definition.agents?.find((one) => one.id === props.agent)
  const product = signed?.runsOn?.product
  const effort = signed?.runsOn?.effort
  useGuard(props.changes.length > 0)
  if (!job) return null
  return (
    <Part className="agent-settings" icon="settings" title={words.title} about={words.about}>
      <dl>
        <Job key={props.agent} {...job} />
        <Fixed title={words.product} value={product === 'claude-code' || product === 'codex' ? words.products[product] : product} />
        <Fixed title={words.model} value={signed?.runsOn?.model} />
        <Fixed title={words.effort} value={effort === 'low' || effort === 'medium' || effort === 'high' ? words.levels[effort] : effort} />
        <Fixed title={words.brief} value={signed?.brief} />
      </dl>
    </Part>
  )
}
