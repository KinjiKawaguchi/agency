// The Japanese catalog: the same `Messages` as the English one, one module per area. Each area registers itself with its two files (`areas/<area>.ts`), so nothing is listed here.
import '../areas/all'
import { catalogOf } from '../registry'
import type { Messages } from '../en'

/** Every area, for a test or a tool that needs the whole catalog. A page takes its words from its own areas, never from this. */
export const ja: Messages = catalogOf('ja')
