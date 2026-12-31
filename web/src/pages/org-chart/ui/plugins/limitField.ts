// The limits of a plugin's rules, as they are typed in its settings. The node decides everything else (whether a rule is kept, and its figures); this is only the typing.
import type { Panel, PanelRule } from '@/api/calls/unitPlugins'
import { durationSeconds } from '../../model/trends/durationText'
import { formatDuration, type DurationUnits } from '../../model/trends/duration'
import type { RuleLimit } from '../../../../../../bindings/RuleLimit'
import { valueProblem } from '../tabs/goal/targetForm'

const UNITS = ['count', 'percent', 'seconds', 'ratio'] as const
type Unit = (typeof UNITS)[number]

export interface LimitField {
  rule: string
  label: string
  kind: 'atMost' | 'atLeast'
  unit: Unit
  /** The owner's own limit, as the node holds it. */
  held: string | undefined
  /** What stands while the owner sets none: the rule's own limit. Not known while the owner has set one, as the node then gives theirs. */
  standing: string | undefined
}

const unitOf = (unit: string): Unit | undefined => UNITS.find((known) => known === unit)

/** The rules whose limit can be typed. One of a kind or a unit this client does not know has no field, and its limit goes back as it is held. */
export function limitFieldsOf(panel: { rules: readonly PanelRule[]; limits?: Panel['limits'] }): LimitField[] {
  return panel.rules.flatMap((rule) => {
    const kind: string = rule.kind
    const unit = unitOf(rule.unit)
    if ((kind !== 'atMost' && kind !== 'atLeast') || unit === undefined) return []
    const held = panel.limits?.find((one) => one.rule === rule.rule)?.limit
    return [{ rule: rule.rule, label: rule.label, kind, unit, held, standing: held === undefined ? rule.limit : undefined }]
  })
}

/** A limit as the field shows it. A span is written as a duration only where that reads back as the very same number of seconds, and is the number of seconds otherwise. */
export function limitText(unit: Unit, value: string, durations: DurationUnits): string {
  if (unit !== 'seconds') return value
  const duration = formatDuration(Number(value), durations)
  return durationSeconds(duration, durations) === value ? duration : value
}

/** What is typed for a limit: none (the rule's own stands), a limit, or something that is none. */
export type TypedLimit = { is: 'none' } | { is: 'limit'; value: string } | { is: 'bad' }

export function typedLimit(field: LimitField, text: string, durations: DurationUnits): TypedLimit {
  const written = text.trim()
  if (written === '') return { is: 'none' }
  // The text of the limit that is held means that limit, whatever its digits.
  if (field.held !== undefined && written === limitText(field.unit, field.held, durations)) return { is: 'limit', value: field.held }
  // The node takes a number without the zeros at its end: 41.50 is 41.5, and 7.0 is 7.
  const number = valueProblem(written) === 'trailingZero' ? written.replace(/\.?0+$/, '') : written
  if (valueProblem(number) === undefined) return { is: 'limit', value: number }
  const seconds = field.unit === 'seconds' ? durationSeconds(written, durations) : undefined
  return seconds === undefined ? { is: 'bad' } : { is: 'limit', value: seconds }
}

/** What was typed, by the rule. A field that was not touched is not in it. */
export type Typed = ReadonlyMap<string, string>

/**
 * The limits to send: those that are held, in their order and as they are held, but for the rules whose field was touched, and after them the new ones. Nothing while a field holds
 * something that is no limit.
 */
export function limitsToSend(held: readonly RuleLimit[], fields: readonly LimitField[], typed: Typed, durations: DurationUnits): RuleLimit[] | undefined {
  const said = new Map<string, TypedLimit>()
  for (const field of fields) {
    const text = typed.get(field.rule)
    if (text !== undefined) said.set(field.rule, typedLimit(field, text, durations))
  }
  if ([...said.values()].some((one) => one.is === 'bad')) return undefined
  const isHeld = (rule: string): boolean => held.some((one) => one.rule === rule)
  const limitOf = (rule: string): RuleLimit[] => {
    const one = said.get(rule)
    return one?.is === 'limit' ? [{ rule, limit: one.value }] : []
  }
  return [...held.flatMap((one) => (said.has(one.rule) ? limitOf(one.rule) : [one])), ...fields.filter((field) => !isHeld(field.rule)).flatMap((field) => limitOf(field.rule))]
}
