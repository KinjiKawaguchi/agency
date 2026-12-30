import './ui/styles'
import { lazyPage, loadOnce } from '@/shared/lib/lazyPage'
import { InboxPageSkeleton } from './ui/InboxSkeleton'

/** Fetches the inbox, once however many ask. It can be asked for before it is drawn (app/inboxAhead.ts). */
export const fetchInbox = loadOnce(() => import('./ui/DeskPage').then((page) => ({ default: page.DeskPage })))

/** The inbox. Its script is fetched apart from the first script; its skeleton, which that script holds, stands in its place until it is here. */
export const DeskPage = lazyPage(fetchInbox, InboxPageSkeleton)
export const RequestSide = lazyPage(() => import('./ui/side/RequestSide'))
