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

/** What a rule says under its name, piece by piece: the plugin, where it is attached when that is above this unit, and the figures. */
function metaOf(one: RuleToKeep, from: string, figures: readonly string[]): Array<{ text: string; isFigure: boolean }> {
  return [{ text: one.pluginLabel, isFigure: false }, ...(one.isReference ? [{ text: from, isFigure: false }] : []), ...figures.map((text) => ({ text, isFigure: true }))]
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
                {metaOf(one, t.unitPlugins.from(unitLabel(one.attachedTo)), figuresOf(one.rule, text, t.durationUnits)).map((piece, index, all) => (
                  // A figure stays whole: the line breaks between pieces, never between a number and its unit.
                  <span key={index} className={piece.isFigure ? 'plugin-figure' : undefined}>
                    {piece.text}
                    {index === all.length - 1 ? '' : ' · '}
                  </span>
                ))}
              </span>
            </span>
            <span className="plugin-rule-state">{text.states[one.standing]}</span>
          </li>
        ))}
      </ul>
    </section>
  )
}
