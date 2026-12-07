import type { PanelRule } from '../../api/calls/unitPlugins'
import { formatDuration, type DurationUnits } from '../../evaluation/duration'
import { tidy } from '../../evaluation/formatDuration'
import { MINUTE_SECONDS } from '../../evaluation/time'
import type { Messages } from '../../i18n/en'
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

/**
 * The figures a rule shows under its name: the measure where the plugin gave one, and the limit where the owner or the plugin set one. A rule with no limit says so; a rule that was not
 * read has no measure to show, and none is made up.
 */
export function figuresOf(rule: PanelRule, words: RuleWords, durations: DurationUnits): string[] {
  const now = rule.measure === undefined ? [] : [words.now(figureText(rule.unit, rule.measure, words, durations))]
  if (rule.limit !== undefined) return [...now, words.limit(figureText(rule.unit, rule.limit, words, durations))]
  return ruleStandingOf(rule) === 'off' ? [...now, words.noLimit] : now
}
