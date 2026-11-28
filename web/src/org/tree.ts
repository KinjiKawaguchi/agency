import type { OrgDefinition, OrgRef, Department, Person, TeamPlace } from '../api/clientApi'
import type { Team } from '../api/teams'
import type { PersonStatus, TeamView } from '../api/teamview'
import { summarize, type TeamSummary } from '../overview/summary'
import { presenceOf, type Presence } from '../people/state'

export interface AgentNode {
  person: PersonStatus
  presence: Presence
  isLead: boolean
}

export interface TeamNode {
  kind: 'team'
  team: TeamPlace
  /** Absent while the team is being read, and when it could not be read. */
  view: TeamView | undefined
  /** The team is being read (and tried again if it is not ready): its box shows a skeleton, not a failure. */
  isLoading: boolean
  agents: AgentNode[]
  working: number
  /** Where the team's data comes from: a copy of an old read says so on the box. */
  source: Team['source'] | undefined
  /** What the overview says of the team: requests waiting on the viewer, blocked work, who is working. Absent when the team could not be read. */
  signals: TeamSummary | undefined
}

export interface PersonNode {
  kind: 'person'
  person: Person
  isYou: boolean
}

export interface DepartmentNode {
  kind: 'department'
  department: Department
  head: Person | undefined
  children: UnitChild[]
  /** Requests that are the viewer's anywhere below. */
  mine: Mine
}

/** An org in the chart of every org: what the node says of it, and its units. */
export interface OrgNode {
  kind: 'org'
  org: OrgRef
  /** Absent while the org's definition is loading or when it could not be read. */
  children: UnitChild[]
  mine: Mine
  state: 'ready' | 'loading' | 'failed'
}

/**
 * The requests that are the viewer's below a unit: a number only once every team below has answered. While one is
 * still being read the count is `loading`, and when one could not be read it is `unknown`: a sum of the teams that
 * answered would pass for the whole.
 */
export type Mine = number | 'loading' | 'unknown'

export type UnitChild = DepartmentNode | TeamNode | PersonNode | OrgNode

/** A step of the way from the org down to the focus. */
export interface PathStep {
  kind: 'department' | 'team'
  id: string
  label: string
}

export interface OrgTree {
  /** The department or the team the chart is focused on, or `undefined` for the whole organization. */
  focus: DepartmentNode | TeamNode | undefined
  /** What hangs directly under the top box: a department's departments, teams and people; a team's agents are the team's own, drawn under its box. */
  children: UnitChild[]
  /** The way from the org down to the focus: the departments above it, then it; none when the chart is not focused. */
  path: readonly PathStep[]
  /** A focus was asked for that the org does not have. */
  isMissing: boolean
}

/** The `org/team` keys of the teams that are still being read. */
export type Loading = ReadonlySet<string>

function teamNode(place: TeamPlace, teams: readonly Team[], orgId: string, loading: Loading): TeamNode {
  const found = teams.find((one) => one.view.org === orgId && one.view.team === place.id)
  if (found === undefined) return { kind: 'team', team: place, view: undefined, isLoading: loading.has(`${orgId}/${place.id}`), source: undefined, agents: [], working: 0, signals: undefined }
  const { view, waitingOnViewer } = found
  const agents = view.people
    .filter((person) => person.kind === 'agent')
    .map((person) => ({ person, presence: presenceOf(person, waitingOnViewer), isLead: person.role === 'lead' }))
  return {
    kind: 'team',
    team: place,
    view,
    isLoading: false,
    agents,
    working: agents.filter((agent) => agent.person.state === 'working').length,
    source: found.source,
    signals: summarize(found),
  }
}

function mineOfChild(child: UnitChild): Mine {
  if (child.kind === 'person') return 0
  if (child.kind === 'team') return child.signals === undefined ? (child.isLoading ? 'loading' : 'unknown') : child.signals.mine
  return child.mine
}

function mineOf(children: readonly UnitChild[]): Mine {
  const counts = children.map(mineOfChild)
  if (counts.includes('loading')) return 'loading'
  if (counts.includes('unknown')) return 'unknown'
  return counts.reduce<number>((sum, count) => sum + (typeof count === 'number' ? count : 0), 0)
}

/** A department's departments, teams, and people, in that order. `null` is the top of the organization. */
function childrenOf(parent: string | null, definition: OrgDefinition, teams: readonly Team[], viewerAccount: string, loading: Loading): UnitChild[] {
  const departments = definition.departments
    .filter((department) => department.parent === parent)
    .map((department): DepartmentNode => {
      const children = childrenOf(department.id, definition, teams, viewerAccount, loading)
      return { kind: 'department', department, head: definition.people.find((person) => person.id === department.head), children, mine: mineOf(children) }
    })
  const places = definition.teams.filter((place) => place.department === parent).map((place) => teamNode(place, teams, definition.org, loading))
  const people = definition.people
    .filter((person) => person.department === parent)
    .map((person): PersonNode => ({ kind: 'person', person, isYou: person.account === viewerAccount }))
  return [...departments, ...places, ...people]
}

function findDepartment(children: readonly UnitChild[], id: string): DepartmentNode | undefined {
  for (const child of children) {
    if (child.kind !== 'department') continue
    if (child.department.id === id) return child
    const inside = findDepartment(child.children, id)
    if (inside !== undefined) return inside
  }
  return undefined
}

function findTeam(children: readonly UnitChild[], id: string): TeamNode | undefined {
  for (const child of children) {
    if (child.kind === 'team' && child.team.id === id) return child
    if (child.kind === 'department') {
      const inside = findTeam(child.children, id)
      if (inside !== undefined) return inside
    }
  }
  return undefined
}

/** The departments from the top down to this one (this one last), by the parent each names; a loop in the definition ends the way. */
function departmentsTo(definition: OrgDefinition, id: string | undefined): PathStep[] {
  const way: PathStep[] = []
  const seen = new Set<string>()
  for (let at = definition.departments.find((one) => one.id === id); at !== undefined && !seen.has(at.id); at = definition.departments.find((one) => one.id === at?.parent)) {
    seen.add(at.id)
    way.unshift({ kind: 'department', id: at.id, label: at.label })
  }
  return way
}

/** The chart of an organization, optionally focused on one department or one team, and everything below it. */
export function buildOrgTree(definition: OrgDefinition, teams: readonly Team[], viewerAccount: string, focus: { unit?: string | undefined; team?: string | undefined } = {}, loading: Loading = new Set()): OrgTree {
  const whole = childrenOf(null, definition, teams, viewerAccount, loading)
  if (focus.team !== undefined) {
    const team = findTeam(whole, focus.team)
    if (team === undefined) return { focus: undefined, children: whole, path: [], isMissing: true }
    const place = definition.teams.find((one) => one.id === team.team.id)
    return { focus: team, children: [], path: [...departmentsTo(definition, place?.department ?? undefined), { kind: 'team', id: team.team.id, label: team.team.label }], isMissing: false }
  }
  if (focus.unit !== undefined) {
    const department = findDepartment(whole, focus.unit)
    if (department === undefined) return { focus: undefined, children: whole, path: [], isMissing: true }
    return { focus: department, children: department.children, path: departmentsTo(definition, department.department.id), isMissing: false }
  }
  return { focus: undefined, children: whole, path: [], isMissing: false }
}

export interface OrgInput {
  org: OrgRef
  /** The org's signed definition, once read. */
  definition: OrgDefinition | undefined
  /** Whether reading it failed. */
  failed: boolean
}

/** Every org of the account side by side, each with its departments, teams, and people, and the signals of the overview. */
export function buildAllOrgsTree(orgs: readonly OrgInput[], teams: readonly Team[], viewerAccount: string, loading: Loading = new Set()): OrgNode[] {
  return orgs.map(({ org, definition, failed }): OrgNode => {
    if (definition === undefined) return { kind: 'org', org, children: [], mine: failed ? 'unknown' : 'loading', state: failed ? 'failed' : 'loading' }
    const children = childrenOf(null, definition, teams, viewerAccount, loading)
    return { kind: 'org', org, children, mine: mineOf(children), state: 'ready' }
  })
}
