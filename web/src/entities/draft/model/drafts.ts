import { PLACE_ID, type Place } from '@/shared/lib/placeId'

/** What the viewer has typed or picked for one item, kept until it is sent: the words, the option, and the place of the request's page the words are about, when they are about one. */
export interface Draft {
  text: string
  choice: string | null
  place?: Place
}

export const EMPTY_DRAFT: Draft = { text: '', choice: null }

/** What is chosen after the option `key` is pressed: that option, or nothing when it was the chosen one (a choice is taken back by pressing it again, before deciding). */
export const choiceAfterPress = (choice: string | null, key: string): string | null => (choice === key ? null : key)

export type Drafts = ReadonlyMap<string, Draft>

export const draftOf = (drafts: Drafts, key: string): Draft => drafts.get(key) ?? EMPTY_DRAFT

export const withDraft = (drafts: Drafts, key: string, change: Partial<Draft>): Drafts =>
  new Map([...drafts, [key, { ...draftOf(drafts, key), ...change }]])

export const withoutDraft = (drafts: Drafts, key: string): Drafts => new Map([...drafts].filter(([one]) => one !== key))

/** Clear the draft that went to the outbox while keeping any edits made during signing. */
export const afterDraftSent = (drafts: Drafts, key: string, sent: Draft): Drafts =>
  isSameDraft(draftOf(drafts, key), sent) ? withoutDraft(drafts, key) : drafts

const isPlace = (value: unknown): value is Place =>
  typeof value === 'object' && value !== null && 'id' in value && typeof value.id === 'string' && PLACE_ID.test(value.id) && 'heading' in value && typeof value.heading === 'string' && value.heading !== ''

/** A draft as it is kept: its words, its option or none, and a place of the form a page's places have, or none. */
export const isDraft = (value: unknown): value is Draft =>
  typeof value === 'object' &&
  value !== null &&
  'text' in value &&
  typeof value.text === 'string' &&
  'choice' in value &&
  (value.choice === null || typeof value.choice === 'string') &&
  (!('place' in value) || value.place === undefined || isPlace(value.place))

/** A draft the outbox gives back: as it is when its place is of a page's form, else its words and its option only. */
export const draftFromKept = (kept: { text: string; choice: string | null; place?: unknown }): Draft => (isDraft(kept as unknown) ? (kept as Draft) : { text: kept.text, choice: kept.choice })

/**
 * A draft the outbox gives back, over what was written on the item since it was sent: the kept words go in front of the new ones, and the option picked since stays.
 * A place is kept only where it is true of all the words: of two sets of words, the one both are about; else the one picked since, or the kept one's.
 */
export const givenBack = (since: Draft, kept: Draft): Draft => {
  const hasNewWords = since.text.trim() !== ''
  const hasKeptWords = kept.text.trim() !== ''
  const includesKept = kept.text !== '' && since.text.startsWith(kept.text)
  const picked = since.place ?? (hasNewWords ? undefined : kept.place)
  const place = hasNewWords && hasKeptWords && !includesKept && !isSamePlace(since.place, kept.place) ? undefined : picked
  const both = hasKeptWords && !includesKept ? `${kept.text}\n\n${since.text}` : since.text
  return { text: hasNewWords ? both : kept.text, choice: since.choice ?? kept.choice, ...(place === undefined ? {} : { place }) }
}

const isSamePlace = (one: Place | undefined, other: Place | undefined): boolean => one?.id === other?.id && one?.heading === other?.heading

function isSameDraft(one: Draft | undefined, other: Draft): boolean {
  // Stryker disable next-line ConditionalExpression,EqualityOperator: a draft is equal to itself field by field, so this line only spares the comparison
  if (one === other) return true
  return one !== undefined && one.text === other.text && one.choice === other.choice && isSamePlace(one.place, other.place)
}
