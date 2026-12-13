import { ApiError } from '../errors'
import { MalformedAnswer } from '../malformedAnswer'
import type { Target } from '../routes'

/** What a feature's calls are made with: the client's own ways to send a read, a write and a removal. The transport owns the sign-in, the token and the timing; a feature owns its routes and its readers. */
export interface Transport {
  /** A read. With `as: 'bytes'` it is of a file and not of JSON: the bytes exactly as the node sent them (what is in a file is not a label to make printable), and `T` is `ArrayBuffer`. */
  get: <T>(target: Target<`GET ${string}`>, signal?: AbortSignal, as?: 'json' | 'bytes') => Promise<T>
  post: <T>(target: Target<`POST ${string}`>, body: unknown, keepalive?: boolean) => Promise<T>
  /** A PUT replaces what is at the route with its body: the write token and JSON, as a POST. */
  put: <T>(target: Target<`PUT ${string}`>, body: unknown) => Promise<T>
  /** A DELETE has the write token and no body. */
  remove: (target: Target<`DELETE ${string}`>) => Promise<unknown>
}

/** Reads an answer the node gave; one that is not what the route promises is a 503, "could not answer", not a crash of the screen. */
export const checked =
  <T,>(read: (raw: unknown) => T) =>
  (raw: unknown): T => {
    try {
      return read(raw)
    } catch (error) {
      throw error instanceof MalformedAnswer ? new ApiError(error.message, 503) : error
    }
  }
