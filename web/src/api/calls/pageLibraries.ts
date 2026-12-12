import { at } from '../routes'
import type { Transport } from './transport'

// The libraries a request's page names are asked of the home node and of nobody else (docs/protocol.md, "Request pages"). The page imports this module and makes the call with `api.calls(pageLibraryCalls)`, so
// it is fetched with the screen that draws a page and not with the script every page loads.

/** The route that gives one library of the list by its exact address. */
export const LIBRARY_ROUTE = 'GET /api/page-libs'

export interface PageLibraryCalls {
  /** The bytes of one library of the list, from the home node. A refusal (not on the list, not found, too large) rejects, and the page is drawn without the library. */
  pageLibrary: (url: string, signal: AbortSignal) => Promise<ArrayBuffer>
}

export const pageLibraryCalls = ({ get }: Transport): PageLibraryCalls => ({
  pageLibrary: (url, signal) => get<ArrayBuffer>(at(LIBRARY_ROUTE, {}, { url }), signal, 'bytes'),
})
