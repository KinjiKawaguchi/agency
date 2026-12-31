import type { PanelRule } from '@/api/calls/unitPlugins'
import { formatDuration, type DurationUnits } from '../../model/trends/duration'
import { tidy } from '../../model/trends/formatDuration'
import { MINUTE_SECONDS } from '../../model/trends/time'
import type { Messages } from '@/i18n/en'
import { ruleStandingOf } from './panelRules'

type RuleWords = Messages['unitPlugins']['rules']

/** A figure of a rule in its unit, as the node gave it: the text is the node's decimal and is never turned into another number, except that a span is written in the unit that reads best. */
export function figureText(unit: string, value: string, words: RuleWords, durations: DurationUnits): string {
  if (unit === 'seconds') {
    const seconds = Number(value)
    if (!Number.isFinite(seconds)) return value
    return seconds < MINUTE_SECONDS ? words.value.seconds(tidy(seconds)) : formatDuration(seconds, durations)
  }
  if (unit === 'count') return words.value.count(value)
  if (unit === 'percent') return words.value.percent(value)
  return words.value.ratio(value)
}

/** The kinds whose limit has a word: a kind a newer node writes has none, for 上限 or 下限 would say a direction the client does not know. */
function isKnownKind(kind: string): kind is 'atMost' | 'atLeast' {
  return kind === 'atMost' || kind === 'atLeast'
}

/**
 * The figures a rule shows under its name: the measure where the plugin gave one, and the limit where the owner or the plugin set one, named by the rule's kind (上限 for a maximum,
 * 下限 for a minimum). A rule with no limit says so; a rule that was not read has no measure to show, and none is made up. The limit of a kind this client does not know is left out.
 */
export function figuresOf(rule: PanelRule, words: RuleWords, durations: DurationUnits): string[] {
  const now = rule.measure === undefined ? [] : [words.now(figureText(rule.unit, rule.measure, words, durations))]
  if (!isKnownKind(rule.kind)) return now
  if (rule.limit !== undefined) return [...now, words.limit[rule.kind](figureText(rule.unit, rule.limit, words, durations))]
  return ruleStandingOf(rule) === 'off' ? [...now, words.noLimit[rule.kind]] : now
}
