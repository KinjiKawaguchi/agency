import { lazy } from 'react'
import { askAgain } from '@/shared/lib/loading'

/** Load when the settings page is opened. Each panel shares the chart’s pending changes. */
export const TeamSettings = lazy(() => askAgain(() => import('./TeamSettings')))
export const AgentSettings = lazy(() => askAgain(() => import('./AgentSettings')))
