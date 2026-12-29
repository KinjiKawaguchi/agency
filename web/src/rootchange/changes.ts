import type { DeviceChangeOutcome, Me, RootChangeRef } from '../api/clientApi'

const PLAIN_UNITS = ['percent', 'count', 'ratio', 'seconds'] as const

/** A new KPI as far as its sentence says it. */
export type HeldKpi = { label: string; goodWhen: 'higher' | 'lower' } & ({ unit: 'money'; currency: string } | { unit: (typeof PLAIN_UNITS)[number] })

/**
 * A held change as the page reads it from the node's answer. The generated type is what this client is built for; what comes
 * over the wire is checked, since a node newer than the page may send a kind of change it has no words for, or leave a field out.
 */
export type HeldChange = Omit<RootChangeRef, 'kind' | 'member' | 'what' | 'custody' | 'changes' | 'weeklyBudgetUsd' | 'newKpi'> & {
  /** The KPI an `addKpi` asks for. */
  newKpi?: HeldKpi
  kind?: string
  member?: string
  what?: string
  weeklyBudgetUsd?: number
  /** The custodies a `setTalkCustody` lets write to the team's agents, as the node wrote them. */
  custody?: readonly string[]
  /** What a held `unitChange` does, one change to a line, in the node's English. */
  changes?: readonly string[]
}

const text = (value: unknown): string | undefined => (typeof value === 'string' && value !== '' ? value : undefined)

/** A whole number of at least 0, as a budget is; anything else is left out (a screen then shows the node's words). */
const whole = (value: unknown): number | undefined => (typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : undefined)

/** A list of texts: left out unless it is a list and every entry is one, so that a change with a line it cannot read shows the node's own words. */
const texts = (value: unknown): readonly string[] | undefined => {
  if (!Array.isArray(value) || value.length === 0) return undefined
  const read = value.map(text)
  return read.every((one): one is string => one !== undefined) ? read : undefined
}

/** A new KPI: left out unless every part its sentence says is there, so that a change with a unit the page has no word for shows the node's own words. */
const newKpiOf = (value: unknown): HeldKpi | undefined => {
  if (typeof value !== 'object' || value === null) return undefined
  const given = value as Record<string, unknown>
  const [label, goodWhen, unit, currency] = [text(given.label), text(given.goodWhen), text(given.unit), text(given.currency)]
  if (label === undefined || (goodWhen !== 'higher' && goodWhen !== 'lower')) return undefined
  if (unit === 'money') return currency === undefined ? undefined : { label, goodWhen, unit, currency }
  const plain = PLAIN_UNITS.find((one) => one === unit)
  return plain === undefined ? undefined : { label, goodWhen, unit: plain }
}

/** The held changes the node says wait, oldest first as the node gives them; an entry that is not one is left out. */
export function rootChangesOf(me: Me): HeldChange[] {
  const held: unknown = me.rootChanges
  if (!Array.isArray(held)) return []
  return held.flatMap((entry: unknown) => {
    if (typeof entry !== 'object' || entry === null) return []
    const given = entry as Record<string, unknown>
    const [one, orgId, at] = [text(given.id), text(given.org), text(given.receivedAt)]
    if (one === undefined || orgId === undefined || at === undefined) return []
    const fields = {
      what: text(given.what), kind: text(given.kind), member: text(given.member), label: text(given.label), device: text(given.device),
      team: text(given.team), epic: text(given.epic), kpi: text(given.kpi), replaces: text(given.replaces), unit: text(given.unit), value: text(given.value), by: text(given.by),
      weeklyBudgetUsd: whole(given.weeklyBudgetUsd), custody: texts(given.custody), changes: texts(given.changes),
      newKpi: newKpiOf(given.newKpi),
    }
    return [{ id: one, org: orgId, receivedAt: at, ...Object.fromEntries(Object.entries(fields).filter(([, value]) => value !== undefined)) }]
  })
}

/** The outcomes of a device change this client knows: a new one in the generated type is a compile error here, to be worded. */
const KNOWN_OUTCOMES: Record<DeviceChangeOutcome, true> = { applied: true, delivered: true, pending: true, queued: true }

/** What the node answered to a device change, as far as this client says it: held for the root's owner, or an outcome it does not know. */
export type ChangeAnswer = { status: 'pending' } | { status: 'unknown'; message: string } | { status: 'done' }

/**
 * `pending` is the contract, and the page says it in its own words. The node's `message` is used only for an outcome this
 * client does not know, so that it is not shown as a success; an unknown outcome with no message is taken as done.
 */
export function answerOf(result: unknown): ChangeAnswer {
  const answer = typeof result === 'object' && result !== null ? (result as { outcome?: unknown; message?: unknown }) : {}
  if (answer.outcome === 'pending') return { status: 'pending' }
  const message = text(answer.message)
  if (typeof answer.outcome === 'string' && !Object.hasOwn(KNOWN_OUTCOMES, answer.outcome) && message !== undefined) return { status: 'unknown', message }
  return { status: 'done' }
}
