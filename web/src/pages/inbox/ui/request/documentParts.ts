import { onDemand } from '@/shared/lib/loading'

/** Parts that replace the open document when it was handled or could not be read. */
export const missingRequest = onDemand(async () => (await import('./MissingRequest')).MissingRequest)
export const decidedDetail = onDemand(async () => (await import('./DecidedDetail')).DecidedDetail)
export const receipt = onDemand(async () => (await import('./DecidedDetail')).Receipt)
