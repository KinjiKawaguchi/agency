import { useEffect, useId, useState, type FormEvent, type RefObject } from 'react'
import { useMutation, useQueryClient } from '@tanstack/react-query'
import { isAnswerLost } from '@/api/answerLost'
import { unitPluginsCalls, type Panel } from '@/api/calls/unitPlugins'
import { useApi } from '@/api/context'
import { unitPluginsKeyOf, unitPluginsQuery } from '@/api/lazyQueries/unitPlugins'
import { writeFailureText } from '@/api/writeFailure'
import { useI18n } from '@/i18n'
import { Button } from '@/shared/ui/button'
import { Choice } from '@/shared/ui/choice'
import { EditBox } from '@/shared/ui/edit-box'
import { FieldError } from '@/shared/ui/field'
import { Label } from '@/shared/ui/label'
import { PlainInput } from '@/shared/ui/plain-input'
import { PlainSwitch } from '@/shared/ui/plain-switch'
import { SaveButton } from '@/shared/ui/save-button'
import type { RuleLimit } from '../../../../../../bindings/RuleLimit'
import { limitFieldsOf, limitsToSend, limitText, typedLimit, type LimitField, type Typed } from './limitField'
import { everyOf } from './panelRules'
import { draftOf, inputOf, intervalsOf, isChosen, isUnchanged, type SettingsDraft } from './settingsDraft'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/unitPlugins'

/** How long the button's tick is seen before the box closes, in ms. */
const SAVED_FOR = 900

export interface PluginSettingsProps {
  org: string
  unit: string
  /** The panel the settings were opened on: what a save is checked against. */
  opened: Panel
  draft: SettingsDraft
  /** The button that opened them. */
  button: RefObject<HTMLElement | null>
  isSending: boolean
  onSending: (isSending: boolean) => void
  onClose: () => void
  /** The way to take the plugin from the unit, which is asked about first. */
  onRemove: () => void
}

/** A save that stopped before it was sent, or whose answer did not come: the sentence that says which. */
type Stop = 'changed' | 'notRead' | 'notKnown'

/**
 * Saves an attachment. It reads the unit's panels again first and sends nothing when the attachment is no longer what the settings were opened on (a write replaces the attachment, so it
 * would drop what was changed elsewhere); a write whose answer did not come is said to be not known, and the panels are read again.
 */
function useSave({ org, unit, opened, draft: initial, onSending }: PluginSettingsProps) {
  const { locale } = useI18n()
  const api = useApi()
  const client = useQueryClient()
  return useMutation({
    mutationFn: async ({ draft, limits }: { draft: SettingsDraft; limits: readonly RuleLimit[] }): Promise<Stop | undefined> => {
      const fresh = await client.fetchQuery({ ...unitPluginsQuery(api, org, unit, locale), staleTime: 0 }).catch(() => undefined)
      if (fresh === undefined) return 'notRead'
      const own = fresh.panels.find((panel) => panel.plugin === opened.plugin && panel.unit === unit)
      if (!isUnchanged(initial, own === undefined ? undefined : draftOf(own, unit))) return 'changed'
      try {
        await api.calls(unitPluginsCalls).attachPlugin(org, unit, opened.plugin, inputOf(draft, limits))
      } catch (error) {
        if (!isAnswerLost(error)) throw error
        await client.invalidateQueries({ queryKey: unitPluginsKeyOf(org) })
        return 'notKnown'
      }
      await client.invalidateQueries({ queryKey: unitPluginsKeyOf(org) })
      return undefined
    },
    onMutate: () => onSending(true),
    onSettled: () => onSending(false),
    retry: false,
  })
}

/** The field for the limit of one rule. While it is empty, the rule's own limit stands, which it shows in its place. */
function LimitInput({ field, text, isLocked, onChange }: { field: LimitField; text: string; isLocked: boolean; onChange: (text: string) => void }) {
  const { t } = useI18n()
  const id = useId()
  const words = t.unitPlugins.settings
  const isBad = typedLimit(field, text, t.durationUnits).is === 'bad'
  // A span is written with its own unit, but for a bare number, which is one of seconds.
  const shown = text.trim() === '' && field.standing !== undefined ? limitText(field.unit, field.standing, t.durationUnits) : text.trim()
  const measure = field.unit === 'seconds' && !/^[\d.]+$/.test(shown) ? 'plain' : field.unit
  return (
    <div className="unit-plugin-field">
      <Label htmlFor={id}>{field.label}</Label>
      <span>
        <PlainInput id={id} inputMode={field.unit === 'seconds' ? 'text' : 'decimal'} autoComplete="off" value={text} placeholder={field.standing === undefined ? undefined : shown} readOnly={isLocked} aria-invalid={isBad} aria-describedby={isBad ? `${id}-bad` : `${id}-end`} onChange={(event) => onChange(event.target.value)} />
        <small id={`${id}-end`}>{words.bound[field.kind][measure === 'ratio' ? 'plain' : measure]}</small>
      </span>
      {isBad ? <FieldError id={`${id}-bad`}>{field.unit === 'seconds' ? words.badSpan : words.badNumber}</FieldError> : null}
    </div>
  )
}

interface SettingsFieldsProps {
  draft: SettingsDraft
  fields: readonly LimitField[]
  hasRules: boolean
  typed: Typed
  isLocked: boolean
  onDraft: (next: SettingsDraft) => void
  onTyped: (next: Typed) => void
}

function SettingsFields({ draft, fields, hasRules, typed, isLocked, onDraft, onTyped }: SettingsFieldsProps) {
  const { t } = useI18n()
  const words = t.unitPlugins
  const text = words.settings
  const mark = useId()
  return (
    <>
      <div className="unit-plugin-field">
        <span>{text.interval}</span>
        <Choice
          label={text.interval}
          options={intervalsOf(draft).map((seconds) => {
            const { unit: measure, count } = everyOf(seconds)
            return { value: String(seconds), word: words.panel.every[measure](count) }
          })}
          value={String(draft.everySeconds)}
          disabled={isLocked}
          onChange={(seconds) => onDraft({ ...draft, everySeconds: Number(seconds) })}
        />
      </div>
      {fields.map((field) => (
        <LimitInput
          key={field.rule}
          field={field}
          text={typed.get(field.rule) ?? (field.held === undefined ? '' : limitText(field.unit, field.held, t.durationUnits))}
          isLocked={isLocked}
          onChange={(next) => onTyped(new Map([...typed, [field.rule, next]]))}
        />
      ))}
      {!hasRules ? null : (
        <div className="unit-plugin-switch">
          <Label htmlFor={mark}>{text.mark}</Label>
          <PlainSwitch id={mark} isOn={draft.marks} isBusy={isLocked} onPress={() => onDraft({ ...draft, marks: !draft.marks })} />
        </div>
      )}
    </>
  )
}

/** The settings of a plugin on a unit, beside their button: how often it is read, the owner's limits of its rules, whether a broken rule marks the unit in the tree, and the way to take it away. */
export function PluginSettings(props: PluginSettingsProps) {
  const { opened, draft: initial, button, isSending, onClose, onRemove } = props
  const { t } = useI18n()
  const words = t.unitPlugins
  const text = words.settings
  const [draft, setDraft] = useState(initial)
  // stand-in-ok(device): what is typed in this form, and nothing is typed as it opens
  const [typed, setTyped] = useState<Typed>(new Map())
  const save = useSave(props)
  const stop = save.data
  const isSaved = save.isSuccess && stop === undefined
  useEffect(() => {
    if (!isSaved) return
    const timer = window.setTimeout(onClose, SAVED_FOR)
    return () => window.clearTimeout(timer)
  }, [isSaved, onClose])
  const fields = limitFieldsOf(opened)
  const limits = limitsToSend(initial.held.limits, fields, typed, t.durationUnits)
  const isLocked = isSending || isSaved
  const canSave = limits !== undefined && isChosen(draft, limits) && stop !== 'changed'
  const send = (event: FormEvent): void => {
    event.preventDefault()
    if (canSave && !isLocked) save.mutate({ draft, limits })
  }
  const status = save.isSuccess && stop !== undefined ? 'error' : save.status
  return (
    <EditBox button={button} label={text.openFor(opened.label)} isBusy={isSending} onClose={onClose}>
      <form className="unit-plugin-form" onSubmit={send}>
        <h3>{opened.label}</h3>
        <SettingsFields draft={draft} fields={fields} hasRules={opened.rules.length > 0} typed={typed} isLocked={isLocked} onDraft={setDraft} onTyped={setTyped} />
        {stop === undefined ? null : <FieldError>{words.write[stop]}</FieldError>}
        {save.error === null ? null : <FieldError>{writeFailureText(t, text.failed, save.error)}</FieldError>}
        <footer className="unit-plugin-form-end">
          <Button type="button" variant="ghost" size="sm" disabled={isLocked} onClick={onRemove}>
            {words.attach.remove}
          </Button>
          <SaveButton type="submit" size="sm" status={status} words={{ idle: text.save, pending: text.saving, success: text.saved, error: text.saveAgain }} disabled={!canSave} />
        </footer>
      </form>
    </EditBox>
  )
}
