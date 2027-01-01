import type { Messages } from '@/i18n/en'
import { printable } from '@/shared/printable'
import type { HeldChange, HeldKpi } from '@/entities/root-change/@x/root-change-wording'
import { NO_NAMES, type HeldNames, type SeatName } from './names'

type Words = Messages['rootChanges']

/**
 * What a change does, in the page's words from its kind and fields; the node's English `what` for a kind that is not known, for a language that does not word it, or for a change that has
 * lost a field its sentence needs, and a plain line when it has none either. A change is never hidden for being one the page cannot word.
 *
 * A name (a unit, a team, a KPI, a seat) is said as the org's definition gives it, or by its id when the definition could not be read or does not hold it; a project and a label are somebody's text,
 * made printable. The present value of a target or a budget is said only when the definition holds it.
 */
export function describeChange(change: HeldChange, text: Words, names: HeldNames = NO_NAMES): string {
  return pageWordsOf(change, text, names) ?? change.what ?? text.unknownChange
}

/** What a change is called where its card says the rest: a new member by their name, any other change by what it does. */
export function titleOfChange(change: HeldChange, text: Words, names: HeldNames = NO_NAMES): string {
  return change.kind === 'addMember' && change.label !== undefined ? text.addMemberTitle(printable(change.label)) : describeChange(change, text, names)
}

/** What a change does in the page's own words, from its kind and fields alone; nothing where the page would say the node's words. */
export function pageWordsOf(change: HeldChange, text: Words, names: HeldNames = NO_NAMES): string | undefined {
  const { kind, member, label, device } = change
  if (kind === 'addMember' && member !== undefined && label !== undefined) return text.addMember(label, member)
  if (kind === 'addDevice' && member !== undefined && label !== undefined) return text.addDevice(label, member)
  if (kind === 'removeDevice' && member !== undefined && device !== undefined) return text.removeDevice(device, member)
  if (kind === 'renameDevice' && member !== undefined && device !== undefined && label !== undefined) return text.renameDevice(device, label, member)
  // While the org's definition is read for the first time its names are not known: the node's words stand, and are not replaced by ids.
  // A new KPI is said from the change alone: no name of the definition is in it.
  if (text.held === undefined || (kind !== 'addKpi' && names.isReading(change.org))) return undefined
  return heldWords(change, text.held, names)
}

/** What a new KPI is measured in: money by its currency's code, US dollars by name. */
function kpiUnit(kpi: HeldKpi, words: NonNullable<Words['held']>): string {
  if (kpi.unit !== 'money') return words.kpiUnits[kpi.unit]
  return kpi.currency === 'USD' ? words.kpiUnits.usd : printable(kpi.currency)
}

/** A seat that becomes a member: by its name, with its id where the name alone does not tell who is meant, or by its id alone. */
function claimWords(id: string, label: string, words: NonNullable<Words['held']>, seat: SeatName | undefined): string {
  if (seat === undefined) return words.claimSeat(printable(id), printable(label))
  return words.claimNamedSeat(seat.name, seat.isAlone ? undefined : printable(id), printable(label))
}

function heldWords(change: HeldChange, words: NonNullable<Words['held']>, names: HeldNames): string | undefined {
  const { org, kind, member, label, team, epic, kpi, replaces, unit, value, by, weeklyBudgetUsd, custody, changes, newKpi } = change
  const teamName = team === undefined ? undefined : printable(names.team(org, team) ?? team)
  const unitName = unit === undefined ? undefined : printable(names.unit(org, unit) ?? unit)
  const kpiName = (id: string) => printable(names.kpi(org, id) ?? id)
  const present = unit === undefined || kpi === undefined ? undefined : names.target(org, unit, kpi)
  switch (kind) {
    case 'claimSeat':
      return member !== undefined && label !== undefined ? claimWords(member, label, words, names.seat(org, member)) : undefined
    case 'addKpi':
      return newKpi === undefined ? undefined : words.addKpi(printable(newKpi.label), kpiUnit(newKpi, words), words.kpiBetter[newKpi.goodWhen])
    case 'setAim':
      if (teamName === undefined || epic === undefined || kpi === undefined) return undefined
      return replaces === undefined ? words.setAim(teamName, printable(epic), kpiName(kpi)) : words.changeAim(teamName, printable(epic), kpiName(replaces), kpiName(kpi))
    case 'clearAim':
      return teamName !== undefined && epic !== undefined && kpi !== undefined ? words.clearAim(teamName, printable(epic), kpiName(kpi)) : undefined
    case 'setTarget':
      if (unitName === undefined || kpi === undefined || value === undefined || by === undefined) return undefined
      return present === undefined ? words.setTarget(unitName, kpiName(kpi), printable(value), printable(by)) : words.changeTarget(unitName, kpiName(kpi), printable(present.value), printable(present.by), printable(value), printable(by))
    case 'clearTarget':
      return unitName !== undefined && kpi !== undefined ? words.clearTarget(unitName, kpiName(kpi)) : undefined
    case 'setUnitBudget': {
      if (unit === undefined || unitName === undefined || weeklyBudgetUsd === undefined) return undefined
      const before = names.budget(org, unit)
      return before === undefined ? words.setUnitBudget(unitName, weeklyBudgetUsd) : words.changeUnitBudget(unitName, before, weeklyBudgetUsd)
    }
    case 'clearUnitBudget': {
      // The wire does not carry the amount that is taken away: it is said from the definition, and the node's words stand where it cannot be read.
      const before = unit === undefined ? undefined : names.budget(org, unit)
      return unitName !== undefined && before !== undefined ? words.clearUnitBudget(unitName, before) : undefined
    }
    case 'setTalkCustody':
      if (teamName === undefined || custody === undefined) return undefined
      return custody.includes('browser') ? words.talkWithBrowsers(teamName) : custody.includes('hardware') ? words.talkWithHardwareOnly(teamName) : undefined
    case 'unitChange':
      return member !== undefined && unitName !== undefined && changes !== undefined ? words.unitChange(printable(member), unitName, changes.map(printable).join('; ')) : undefined
    default:
      return undefined
  }
}
