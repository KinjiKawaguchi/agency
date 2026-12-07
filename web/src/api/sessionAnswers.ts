// What a node says of this page's session (`GET /api/session`): the write token a page takes when the node started again after it was opened. Only the token is read.
import type { Session } from './clientApi'
import { obj, reading, text } from './shape'

export const readSession = reading<Session>(obj<Pick<Session, 'writeToken'>>({ writeToken: text }), 'session')
