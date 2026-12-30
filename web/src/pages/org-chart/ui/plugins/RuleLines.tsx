import type { PanelRule } from '@/api/calls/unitPlugins'
import { useI18n } from '@/i18n'
import { AlertMark } from '@/shared/ui/alert-mark'
import type { Beyond } from '../../../../../../bindings/Beyond'
import { figuresOf } from './ruleFigures'
import type { RuleToKeep } from './panelRules'
import '@/i18n/areas/durationUnits'
import '@/i18n/areas/unitPlugins'

/** The items that break a rule, only for a rule the node says is broken and only when the plugin named some. */
function beyondOf({ rule, standing }: RuleToKeep): Beyond | undefined {
  return standing === 'broken' && rule.beyond !== undefined && rule.beyond.items.length > 0 ? rule.beyond : undefined
}

/** The figures of a rule as the node gave them. Each stays whole: the line breaks between them, never between a number and its unit. */
function Figures({ rule }: { rule: PanelRule }) {
  const { t } = useI18n()
  return figuresOf(rule, t.unitPlugins.rules, t.durationUnits).map((figure, index) => (
    <span key={index} className="unit-plugin-figure">
      {index === 0 ? '' : ' · '}
      {figure}
    </span>
  ))
}

/** "Not kept: a, b": the names are the first the plugin gave, never all of them. */
function BeyondLine({ beyond }: { beyond: Beyond }) {
  const { t } = useI18n()
  const words = t.unitPlugins.rules.beyond
  return <span className="unit-plugin-rule-beyond">{`${words.label} ${beyond.items.join(words.separator)}`}</span>
}

/** A rule that is not kept, on the row of its plugin: which one, its figures, and what breaks it. */
export function BrokenRule({ one }: { one: RuleToKeep }) {
  const { t } = useI18n()
  const beyond = beyondOf(one)
  return (
    <p className="unit-plugin-broken">
      <AlertMark />
      <span>
        {/* The mark and the colour say it to the eye alone. */}
        <span className="sr-only">{t.unitPlugins.rules.states.broken}</span> <strong>{one.rule.label}</strong> <Figures rule={one.rule} />
        {beyond === undefined ? null : <BeyondLine beyond={beyond} />}
      </span>
    </p>
  )
}

/** Every rule of a plugin, each with where it stands and its figures. How many things break one, when the plugin named some, stands in place of the word. */
export function RuleList({ rules }: { rules: readonly RuleToKeep[] }) {
  const { t } = useI18n()
  const text = t.unitPlugins.rules
  return (
    <ul className="unit-plugin-rule-list" aria-label={text.title}>
      {rules.map((one) => {
        const beyond = beyondOf(one)
        return (
          <li key={one.rule.rule} className={`unit-plugin-rule is-${one.standing}`}>
            <span className="unit-plugin-rule-text">
              <strong>{one.rule.label}</strong>
              <span className="muted unit-plugin-rule-meta">
                <Figures rule={one.rule} />
              </span>
            </span>
            <span className="unit-plugin-rule-state">{beyond === undefined ? text.states[one.standing] : <span className="unit-plugin-figure">{text.beyond.count(beyond.count)}</span>}</span>
          </li>
        )
      })}
    </ul>
  )
}
