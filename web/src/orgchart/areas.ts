// The chart of people and agents, laid out as the areas it draws: the org, and its units nested in it. The node has worked out who reports to whom,
// what each unit holds and what waits in it; this only says where each person and agent is drawn. A head of several units is drawn in each of them
// (where they sit, and as a copy in the others), and the line "reports to" is the node's `reportsTo`, to the card of that person nearest above.
import type { ChartMember, ChartUnit, OrgChart } from '../api/clientApi'

/** What a card says a member is in the area it is drawn in. A member who heads nothing here has none. */
export type Role = 'organization' | 'department' | 'team'

export interface Card {
  /** Unique on the chart: the area and the member. */
  key: string
  member: ChartMember
  role: Role | undefined
  /** Drawn here because they head this area, not because they sit in it. */
  isCopy: boolean
  /** How many areas they head, the org's own included: more than one is a member who heads several. */
  headsCount: number
  /** The unit they sit in, said on a copy; none for a person the org put in no unit. */
  sitsIn: ChartUnit | undefined
}

export interface Area {
  /** The unit's id; the org's own area has none. */
  id: string
  unit: ChartUnit | undefined
  cards: Card[]
  children: Area[]
}

/** A line: the card of a member, and the card of the one they report to. */
export interface Link {
  reporter: string
  manager: string
}

export interface ChartAreas {
  root: Area
  /** Who is the head of an area, as a member (none when the unit names none). */
  headOf: (area: Area) => ChartMember | undefined
  /** The lines: each card with a `reportsTo` to the card of that member nearest above it. */
  links: Link[]
  /** The area a card is in, by its key, and the area above an area, for the lines to fold into the header of what hides them. */
  areaOfCard: ReadonlyMap<string, string>
  parentOfArea: ReadonlyMap<string, string | undefined>
  /** Every area that has something inside it to fold: a card or an area. */
  foldable: readonly string[]
}

const ORG = ''
const NONE: readonly Card[] = []

/** The area of a unit by its id, or nothing. */
export function areaOfUnit(areas: ChartAreas, unit: string): Area | undefined {
  const find = (area: Area): Area | undefined => (area.unit?.id === unit ? area : area.children.map(find).find((found) => found !== undefined))
  return find(areas.root)
}

export function buildAreas(chart: OrgChart): ChartAreas {
  const members = new Map(chart.members.map((member) => [member.id, member]))
  const units = new Map(chart.units.map((unit) => [unit.id, unit]))
  const roleOf = (area: string, memberId: string): Role | undefined => {
    if (area === ORG) return chart.head === memberId ? 'organization' : undefined
    const unit = units.get(area)
    if (unit?.head !== memberId) return undefined
    return unit.team === undefined ? 'department' : 'team'
  }
  const headsCount = (member: ChartMember): number => member.heads.length + (chart.head === member.id ? 1 : 0)
  const cardOf = (area: string, member: ChartMember): Card => {
    const isCopy = (member.unit ?? ORG) !== area
    return { key: `${area}/${member.id}`, member, role: roleOf(area, member.id), isCopy, headsCount: headsCount(member), sitsIn: isCopy && member.unit !== undefined ? units.get(member.unit) : undefined }
  }
  const areas = new Map<string, Area>([[ORG, { id: ORG, unit: undefined, cards: [], children: [] }], ...chart.units.map((unit): [string, Area] => [unit.id, { id: unit.id, unit, cards: [], children: [] }])])
  const parentOfArea = new Map<string, string | undefined>([[ORG, undefined]])
  for (const unit of chart.units) {
    parentOfArea.set(unit.id, unit.parent ?? ORG)
    areas.get(unit.parent ?? ORG)?.children.push(areas.get(unit.id) as Area)
  }
  // In each area: its head first (sitting there or a copy), then whoever sits there, in the order the node gave them.
  for (const [id, area] of areas) {
    const headId = id === ORG ? chart.head : area.unit?.head
    const head = headId === undefined ? undefined : members.get(headId)
    if (head !== undefined) area.cards.push(cardOf(id, head))
    for (const member of chart.members) if ((member.unit ?? ORG) === id && member.id !== headId) area.cards.push(cardOf(id, member))
  }
  const areaOfCard = new Map<string, string>()
  const cardsOf = new Map<string, Card[]>()
  for (const [id, area] of areas) {
    for (const card of area.cards) {
      areaOfCard.set(card.key, id)
      const drawn = cardsOf.get(card.member.id)
      if (drawn === undefined) cardsOf.set(card.member.id, [card])
      else drawn.push(card)
    }
  }
  // A line goes from where a member sits to their manager's card in the nearest area above (or the one they sit in) where they are drawn, else where they sit.
  const links: Link[] = []
  for (const area of areas.values()) {
    for (const card of area.cards) {
      const reportsTo = card.member.reportsTo
      if (card.isCopy || reportsTo === undefined) continue
      const manager = cardsOf.get(reportsTo) ?? NONE
      const there = new Map(manager.map((one) => [areaOfCard.get(one.key) ?? ORG, one]))
      let target: Card | undefined
      for (let at: string | undefined = area.id; at !== undefined && target === undefined; at = parentOfArea.get(at)) target = there.get(at)
      target ??= manager.find((one) => !one.isCopy)
      if (target !== undefined) links.push({ reporter: card.key, manager: target.key })
    }
  }
  const foldable = [...areas.values()].filter((area) => area.id !== ORG && (area.cards.length > 0 || area.children.length > 0)).map((area) => area.id)
  const headOf = (area: Area): ChartMember | undefined => (area.unit?.head === undefined ? undefined : members.get(area.unit.head))
  return { root: areas.get(ORG) as Area, headOf, links, areaOfCard, parentOfArea, foldable }
}
