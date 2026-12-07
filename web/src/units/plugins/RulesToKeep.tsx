import type { ChartUnit } from '../../api/clientApi'
import { useI18n } from '../../i18n'
import { figuresOf } from './ruleFigures'
import type { RuleToKeep } from './panelRules'
import './plugins.css'
import '../../i18n/areas/durationUnits'
import '../../i18n/areas/unitPlugins'

interface Props {
  rules: readonly RuleToKeep[]
  /** The units of the org, to name the unit a rule's plugin is attached to when it is above the one shown. */
  units: readonly ChartUnit[]
  /** Whether the unit has KPI targets: a unit with none says that its rules are what it keeps to. */
  hasTargets: boolean
}

/** The rules of a unit's plugins as rules to keep, each with where it stands and the figures the node gave, apart from the targets of its KPIs. */
export function RulesToKeep({ rules, units, hasTargets }: Props) {
  const { t } = useI18n()
  const text = t.unitPlugins.rules
  const unitLabel = (id: string): string => units.find((one) => one.id === id)?.label ?? id
  return (
    <section className="plugin-rules" aria-label={text.title}>
      <h3>{text.title}</h3>
      {hasTargets ? null : <p className="muted plugin-rules-scope">{text.scope}</p>}
      <ul className="plugin-rule-list">
        {rules.map((one) => (
          <li key={`${one.attachedTo}/${one.plugin}/${one.rule.rule}`} className={`plugin-rule is-${one.standing}`}>
            <span className="plugin-rule-text">
              <strong>{one.rule.label}</strong>
              <span className="muted plugin-rule-meta">
                {[one.pluginLabel, ...(one.isReference ? [text.from(unitLabel(one.attachedTo))] : []), ...figuresOf(one.rule, text, t.durationUnits)].join(' · ')}
              </span>
            </span>
            <span className="plugin-rule-state">{text.states[one.standing]}</span>
          </li>
        ))}
      </ul>
    </section>
  )
}
