import { onDemand } from '@/shared/lib/loading'

const loadPlaces = () => import('./WindowPlaces')

/** The choice of a conversation. A window that opens on a conversation is drawn without it: it is asked for ahead of the press that shows it. */
export const agentList = onDemand(() => loadPlaces().then((module) => module.WindowList))

export const agentWay = onDemand(() => loadPlaces().then((module) => module.AgentWay))
