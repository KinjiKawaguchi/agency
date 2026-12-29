import { onDemand } from '@/shared/lib/loading'

// The parts of what is open whose files come when they are asked for: the script every page loads does not carry them.

export const decidedDetail = onDemand(async () => (await import('./DecidedDetail')).DecidedDetail)
