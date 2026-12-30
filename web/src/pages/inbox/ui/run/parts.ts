import { onDemand } from '@/shared/lib/loading'

/** Going through the requests one after another: its files come as its button is pointed at, focused or pressed. */
export const runScreen = onDemand(async () => (await import('./RunScreen')).RunScreen)
