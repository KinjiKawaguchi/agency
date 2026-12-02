import { ApiError } from '../../../api/errors'

/** As for outcomes, lack of access or a missing org/team is nothing to show, not a failed read to poll. */
export const isNotReadable = (error: unknown): boolean => error instanceof ApiError && (error.status === 403 || error.status === 404)
