import { onDemand } from '@/shared/lib/loading'

/** The choice of a conversation. A window that opens on a conversation is drawn without it: it is asked for ahead of the press that shows it. */
export const agentList = onDemand(() => import('@/features/conversation-list').then((module) => module.AgentList))
