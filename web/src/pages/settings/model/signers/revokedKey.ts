import { ApiError } from '@/api/errors'
import type { RefusalCode } from '../../../../../../bindings/RefusalCode'

/** The node's code for a request whose key an org of the account has revoked: this browser was removed, and only a new key can be added. */
const KEY_REVOKED: RefusalCode = 'deviceKeyRevoked'

/** Whether a failed request was refused because this browser's key is revoked. */
export const isKeyRevoked = (error: unknown): boolean => error instanceof ApiError && error.code === KEY_REVOKED
