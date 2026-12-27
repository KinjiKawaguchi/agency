import { lazyPage } from '@/shared/lib/lazyPage'

/** The talk page and the conversation open in it, each loaded when it is opened. */
export const TalkPage = lazyPage(() => import('./ui/TalkPage').then((page) => ({ default: page.TalkPage })))
export const ConversationPage = lazyPage(() => import('@/features/conversation').then((page) => ({ default: page.ConversationPage })))
