import type { Explanation } from '../../../api/teamview'
import { printable, printableText } from '../../../shared/printable'
import { PAGE_HTML_LIMIT } from '../page/pageLimits'

// What the screen draws of a request's `explanation` (protocol.md, "Rich requests"), worked out once from what the node gave. The node checks the shape and the limits when it
// reads a view; this reads the answer as untrusted all the same, since one request with a part it cannot read must never take the open request down with it: a part that is of
// a type this client does not know, or that lacks what it is drawn from, is left out, and so is a text with nothing in it.

type Dict = Readonly<Record<string, unknown>>

const isRecord = (value: unknown): value is Dict => typeof value === 'object' && value !== null && !Array.isArray(value)

/** A line of the author's: made printable, and nothing when it holds nothing. */
const lineOf = (value: unknown): string | undefined => (typeof value === 'string' && value.trim() !== '' ? printable(value).trim() : undefined)

/** A text of the author's, line breaks kept: made printable, and nothing when it holds nothing. */
const textOf = (value: unknown): string | undefined => (typeof value === 'string' && value.trim() !== '' ? printableText(value).trim() : undefined)

/** A cell: it may be empty (the first header of a table is), so an empty one is kept as it is. */
const cellOf = (value: unknown): string => (typeof value === 'string' ? printable(value) : '')

const recordsOf = (value: unknown): Dict[] => (Array.isArray(value) ? value.filter(isRecord) : [])

export interface DeltaRowModel {
  label: string
  /** The display text of the `from` and the `to` of the row: made printable here, and not a name of anyone. */
  before: string
  after: string
  /** The author's claim that the change is for the better or for the worse; a word this client does not know is none. */
  effect: 'better' | 'worse' | undefined
}

export interface BarModel {
  label: string
  /** The number as it is written: `value` divided by 10 to the power of `decimals`, with no float in between. */
  number: string
  /** How much of the bar is filled, from 0 to 1: a value above `max` fills it. */
  fill: number
}

/** How the node says a text or a cell stands: a word it checked, never a colour or the plugin's own text. A word this client does not know is no tone. */
export type Tone = 'good' | 'warn'

const toneOf = (value: unknown): Tone | undefined => (value === 'good' || value === 'warn' ? value : undefined)

export type PartModel =
  | { kind: 'text'; title: string | undefined; text: string; tone: Tone | undefined }
  | { kind: 'delta'; title: string | undefined; rows: DeltaRowModel[] }
  | { kind: 'table'; title: string | undefined; columns: string[]; rows: string[][]; recommended: number | undefined; tones: Array<Array<Tone | undefined>> }
  | { kind: 'bars'; title: string | undefined; unit: string | undefined; items: BarModel[] }
  | { kind: 'checklist'; title: string | undefined; items: Array<{ text: string; isDone: boolean }> }
  | { kind: 'mock'; title: string | undefined; html: string; fallback: string }
  | { kind: 'caution'; text: string }
  | { kind: 'source'; text: string }

export interface BackgroundModel {
  about: string | undefined
  whyNow: string | undefined
  ifNobodyDecides: string | undefined
  terms: Array<{ term: string; meaning: string }>
}

/** A request's page: its HTML as it was written (it is drawn by a sandbox that cleans it, never made printable here, which would change it), and its words. A page too long to draw has no HTML. */
export interface PageModel {
  html: string | undefined
  fallback: string
}

export interface ExplanationModel {
  summary: string | undefined
  page: PageModel | undefined
  background: BackgroundModel
  parts: PartModel[]
}

/** `value` over 10 to the power of `decimals`, written out from the integer's digits (7.4 is 74 with one decimal). */
export function numberText(value: number, decimals: number): string {
  if (decimals <= 0) return String(value)
  const digits = String(value).padStart(decimals + 1, '0')
  return `${digits.slice(0, -decimals)}.${digits.slice(-decimals)}`
}

const isCount = (value: unknown): value is number => typeof value === 'number' && Number.isInteger(value) && value >= 0

function barsOf(part: Dict): PartModel | undefined {
  const raw = recordsOf(part['items']).filter((item) => lineOf(item['label']) !== undefined && isCount(item['value']))
  if (raw.length === 0) return undefined
  const decimals = typeof part['decimals'] === 'number' && Number.isInteger(part['decimals']) ? Math.min(3, Math.max(0, part['decimals'])) : 0
  const largest = Math.max(...raw.map((item) => item['value'] as number))
  // `max` is the value that fills a bar, in the unit of `value`; none (or 0, which the node refuses) scales to the largest item.
  const fills = typeof part['max'] === 'number' && part['max'] > 0 ? part['max'] : largest
  const items = raw.map((item) => ({ label: lineOf(item['label']) ?? '' /* stand-in-ok(index): filtered above to have a label */, number: numberText(item['value'] as number, decimals), fill: fills === 0 ? 0 : Math.min(1, (item['value'] as number) / fills) }))
  return { kind: 'bars', title: lineOf(part['title']), unit: lineOf(part['unit']), items }
}

function tableOf(part: Dict): PartModel | undefined {
  const columns = Array.isArray(part['columns']) ? part['columns'].map(cellOf) : []
  const given = Array.isArray(part['rows']) ? part['rows'] : []
  const kept = given.flatMap((row, at) => (Array.isArray(row) && row.length === columns.length ? [{ row: row.map(cellOf), at }] : []))
  const rows = kept.map((one) => one.row)
  if (columns.length === 0 || rows.length === 0) return undefined
  // The tones name a row by its place among the rows given, which is kept when a row that cannot be drawn is left out.
  const named = Array.isArray(part['tones']) ? part['tones'].filter(isRecord) : []
  const tones = kept.map((one) => columns.map((_, column) => toneOf(named.find((tone) => tone['row'] === one.at && tone['column'] === column)?.['tone'])))
  const marked = part['recommended']
  const recommended = typeof marked === 'number' && Number.isInteger(marked) && marked >= 1 && marked < columns.length ? marked : undefined
  return { kind: 'table', title: lineOf(part['title']), columns, rows, recommended, tones }
}

function deltaOf(part: Dict): PartModel | undefined {
  const rows = recordsOf(part['rows']).flatMap((row): DeltaRowModel[] => {
    const label = lineOf(row['label'])
    const before = lineOf(row['from'])
    const after = lineOf(row['to'])
    if (label === undefined || before === undefined || after === undefined) return []
    return [{ label, before, after, effect: row['effect'] === 'better' || row['effect'] === 'worse' ? row['effect'] : undefined }]
  })
  return rows.length === 0 ? undefined : { kind: 'delta', title: lineOf(part['title']), rows }
}

function checklistOf(part: Dict): PartModel | undefined {
  const items = recordsOf(part['items']).flatMap((item) => {
    const text = lineOf(item['text'])
    return text === undefined ? [] : [{ text, isDone: item['done'] === true }]
  })
  return items.length === 0 ? undefined : { kind: 'checklist', title: lineOf(part['title']), items }
}

/** The most characters of a mock's HTML that is drawn (the node's limit, protocol.md "Mocks"); a longer one is told in words only. */
export const MOCK_HTML_LIMIT = 60_000

/**
 * A mock: its HTML is kept as it was written (it is drawn by a sandbox that cleans it, never made printable here, which would change it), and its words are the fallback. A mock that has
 * no HTML to draw, or too much, is told in its words as a text; one without words is left out.
 */
function mockOf(part: Dict): PartModel | undefined {
  const fallback = textOf(part['fallback'])
  if (fallback === undefined) return undefined
  const title = lineOf(part['title'])
  const html = part['html']
  if (typeof html !== 'string' || html.trim() === '' || html.length > MOCK_HTML_LIMIT) return { kind: 'text', title, text: fallback, tone: undefined }
  return { kind: 'mock', title, html, fallback }
}

/** One part as it is drawn, or nothing when its type is not known here or it has nothing to draw. */
function partOf(part: Dict): PartModel | undefined {
  const type = part['type']
  if (type === 'text') {
    const text = textOf(part['text'])
    return text === undefined ? undefined : { kind: 'text', title: lineOf(part['title']), text, tone: toneOf(part['tone']) }
  }
  if (type === 'caution' || type === 'source') {
    const text = textOf(part['text'])
    return text === undefined ? undefined : { kind: type, text }
  }
  if (type === 'delta') return deltaOf(part)
  if (type === 'table') return tableOf(part)
  if (type === 'bars') return barsOf(part)
  if (type === 'checklist') return checklistOf(part)
  if (type === 'mock') return mockOf(part)
  return undefined
}

/** The page of an explanation, or nothing when it has no words to stand in for it (a page that cannot be drawn must still say what it shows). */
function pageOf(page: unknown): PageModel | undefined {
  if (!isRecord(page)) return undefined
  const fallback = textOf(page['fallback'])
  if (fallback === undefined) return undefined
  const html = page['html']
  return { html: typeof html === 'string' && html.trim() !== '' && html.length <= PAGE_HTML_LIMIT ? html : undefined, fallback }
}

function backgroundOf(background: unknown): BackgroundModel {
  const given = isRecord(background) ? background : {}
  const terms = recordsOf(given['terms']).flatMap((entry) => {
    const term = lineOf(entry['term'])
    const meaning = textOf(entry['meaning'])
    return term === undefined || meaning === undefined ? [] : [{ term, meaning }]
  })
  return { about: textOf(given['about']), whyNow: textOf(given['whyNow']), ifNobodyDecides: textOf(given['ifNobodyDecides']), terms }
}

/** Whether an explanation has a page that can be drawn or told in words: then the page takes the open request's main area. */
export const hasPageIn = (explanation: Explanation | undefined): boolean => isRecord(explanation) && pageOf((explanation as Dict)['page']) !== undefined

/** What is drawn of an explanation, in the order it is given; a request whose explanation has nothing to draw has none. */
export function modelOf(explanation: Explanation | undefined): ExplanationModel | undefined {
  if (!isRecord(explanation)) return undefined
  const summary = lineOf(explanation['summary'])
  const background = backgroundOf(explanation['background'])
  const parts = (Array.isArray(explanation['parts']) ? explanation['parts'] : []).flatMap((part) => (isRecord(part) ? [partOf(part)] : [])).filter((part): part is PartModel => part !== undefined)
  // `page` is read from the answer as untrusted data, like every member here: the generated type of an explanation names it once the node gives it.
  const page = pageOf((explanation as Dict)['page'])
  const hasBackground = background.about !== undefined || background.whyNow !== undefined || background.ifNobodyDecides !== undefined || background.terms.length > 0
  return summary === undefined && page === undefined && !hasBackground && parts.length === 0 ? undefined : { summary, page, background, parts }
}

/** Whether a part is drawn across the whole width (text, a table, a caution, a source); the others are small and stand two to a row where the width allows. */
const isWideKind = (part: PartModel): boolean => part.kind === 'text' || part.kind === 'table' || part.kind === 'mock' || part.kind === 'caution' || part.kind === 'source'

/** For each part, whether it is drawn across the whole width: a small part that stands alone between wide ones would leave half a row empty. */
export function wideFlagsOf(parts: readonly PartModel[]): boolean[] {
  return parts.map((part, index) => isWideKind(part) || ((parts[index - 1] === undefined || isWideKind(parts[index - 1] as PartModel)) && (parts[index + 1] === undefined || isWideKind(parts[index + 1] as PartModel))))
}
