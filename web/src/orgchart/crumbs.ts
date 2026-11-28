import type { Crumb } from './ChartCrumbs'
import { searchFor, type ChartFocus } from './focus'

/** One step down the chart from the org: its label, and the focus that shows it. */
export interface Step {
  label: string
  focus: ChartFocus
}

/**
 * The way from the top of the chart to the focused node: every org first when the account has several (the chart of every org is the top), then the org,
 * then each node down to the focus. The last step is where the viewer is.
 */
export function crumbsOf(options: { hasSeveralOrgs: boolean; everyOrgLabel: string; org: { id: string; label: string }; steps: readonly Step[] }): Crumb[] {
  return [
    ...(options.hasSeveralOrgs ? [{ label: options.everyOrgLabel, search: { org: 'all' } }] : []),
    { label: options.org.label, search: searchFor(options.org.id) },
    ...options.steps.map((step) => ({ label: step.label, search: searchFor(options.org.id, step.focus) })),
  ]
}
