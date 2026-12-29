import { onDemand } from '@/shared/lib/loading'

// The parts of what is open whose files come when they are asked for: the script every page loads does not carry them.

export const openRequest = onDemand(async () => (await import('./InboxItem')).InboxItem)
export const commentDrawer = onDemand(async () => (await import('./places/CommentDrawer')).default)
export const decidedDetail = onDemand(async () => (await import('./DecidedDetail')).DecidedDetail)
