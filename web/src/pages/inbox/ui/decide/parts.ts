import { onDemand } from '@/shared/lib/loading'

// The parts of deciding whose files come when they are asked for: the script every page loads does not carry them.

export const decideBox = onDemand(async () => (await import('./DecideBox')).DecideBox)
export const confirmSend = onDemand(async () => (await import('./ConfirmSend')).ConfirmSend)
