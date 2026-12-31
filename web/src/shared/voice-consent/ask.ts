import { onDemand } from '@/shared/lib/loading'

/** The question's own files, with its picture and the dialog: they come when it is first asked. */
export const askVoice = onDemand(async () => (await import('./AskVoice')).AskVoice)
