import { Link, useNavigate } from '@tanstack/react-router'
import { Suspense } from 'react'
import type { OrgChart } from '../api/clientApi'
import { useI18n } from '../i18n'
import { TAB_VIEWS, UNIT_ACTIONS } from './tabs'
import { UNIT_TABS, type UnitTab } from './unitTabs'
import './units.css'
import '../i18n/areas/orgUnits'

interface Props {
  org: string
  chart: OrgChart
  /** The unit whose page it is. */
  unit: string
  tab: UnitTab
  /** The assignee the address narrows the tasks to, if any. */
  assignee?: string | undefined
}

/**
 * The page of one unit, the right side of the org screen: its name, its head, and the tabs of what the unit has. Each tab is an empty frame until the
 * slice of the screen that fills it (state, tasks, budget, goal, results), so the page never shows a value the node has not given.
 */
export function UnitPage({ org, chart, unit, tab, assignee }: Props) {
  const { t } = useI18n()
  const navigate = useNavigate()
  const text = t.orgUnits.page
  const shown = chart.units.find((one) => one.id === unit)
  if (shown === undefined) {
    return (
      <div className="unit-page">
        <BackToUnits org={org} />
        <div className="empty">
          <strong>{text.notFound.title}</strong>
          <p className="muted">{text.notFound.text}</p>
        </div>
      </div>
    )
  }
  const View = TAB_VIEWS[tab]
  const head = shown.head === undefined ? undefined : chart.members.find((member) => member.id === shown.head)
  return (
    <div className="unit-page">
      <BackToUnits org={org} />
      <header className="unit-head">
        <h2>{shown.label}</h2>
        {head === undefined ? null : <p className="muted">{text.head(head.label)}</p>}
      </header>
      <div className="unit-tabrow">
        <nav className="unit-tabs" aria-label={text.tabsLabel(shown.label)}>
          {UNIT_TABS.map((one) => (
            <Link key={one} to="/org/{-$org}/{-$unit}" params={{ org, unit }} search={{ tab: one }} replace aria-current={one === tab ? 'page' : undefined}>
              {text.tabs[one]}
            </Link>
          ))}
        </nav>
        <div className="unit-actions">
          <Suspense fallback={null}>
            {UNIT_ACTIONS.map((Action, index) => (
              <Action key={index} org={org} chart={chart} unit={unit} />
            ))}
          </Suspense>
        </div>
      </div>
      <div className="unit-frame" role="region" aria-label={text.tabs[tab]}>
        {View === undefined ? null : (
          <Suspense fallback={null}>
            <View
              org={org}
              chart={chart}
              unit={unit}
              assignee={assignee}
              onAssignee={(next) => void navigate({ to: '/org/{-$org}/{-$unit}', params: { org, unit }, search: { tab, ...(next === undefined ? {} : { assignee: next }) }, replace: true })}
            />
          </Suspense>
        )}
      </div>
    </div>
  )
}

/** On a phone the page is a screen of its own, and this goes back to the list; wide, the list is beside it and this is not drawn. */
function BackToUnits({ org }: { org: string }) {
  const { t } = useI18n()
  return (
    <Link className="unit-back" to="/org/{-$org}/{-$unit}" params={{ org, unit: undefined }}>
      ‹ {t.orgUnits.page.back}
    </Link>
  )
}
