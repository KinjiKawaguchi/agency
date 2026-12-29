// A team's snapshot (`GET /api/orgs/{org}/teams/{team}/view`): who is doing what, the requests that wait, the work and the forecasts. It is read once, here, before the desk, the
// overview or a unit's page sees it, so that none of them indexes into a list or a field that is not there.
import type { RequestHold, RequestInTalk, TeamSnapshot } from './clientApi'
import type { Part, TeamRequest, TeamView } from './teamview'
import { count, flag, list, maybe, dict, obj, reading, tagged, text, word } from './shape'

type Of<T> = T extends Array<infer Item> ? Item : never

const person = obj<Of<TeamView['people']>>({
  id: text,
  label: text,
  kind: word(),
  role: word(),
  state: word(),
  since: maybe(text),
  waitingOn: maybe(tagged('kind', { person: obj({ person: text }) })),
  status: text,
  holding: list(text),
  talkWith: maybe(text),
})

const option = obj<Of<TeamRequest['options']>>({ key: text, text, isRecommended: flag, detail: maybe(text) })

const message = obj<Of<NonNullable<TeamRequest['thread']>>>({ from: text, text, choice: maybe(text), by: maybe(text), at: text })

// A part of an explanation says what it is by `type`; one the page does not know is let through, and the explanation's screen leaves it out.
const part = tagged<Part>('type', {
  text: obj({ title: maybe(text), text }),
  delta: obj({ title: maybe(text), rows: list(obj({ label: text, from: text, to: text, effect: maybe(word()) })) }),
  table: obj({ title: maybe(text), columns: list(text), rows: list(list(text)), recommended: maybe(count) }),
  bars: obj({ title: maybe(text), items: list(obj({ label: text, value: count })), decimals: maybe(count), max: maybe(count), unit: maybe(text) }),
  checklist: obj({ title: maybe(text), items: list(obj({ text, done: flag })) }),
  caution: obj({ text }),
  source: obj({ text }),
  mock: obj({ title: text, html: text, fallback: text }),
})

const explanation = obj<NonNullable<TeamRequest['explanation']>>({
  summary: text,
  background: obj({ about: text, whyNow: text, ifNobodyDecides: text, terms: maybe(list(obj({ term: text, meaning: text }))) }),
  parts: list(part),
  // The node drops a page that does not parse or passes its bounds, so one that is here has both members.
  page: maybe(obj({ html: text, fallback: text })),
})

/** A request as a team's view gives it; the decision log gives one back, as the node read it when it was decided (`decisionsAnswers`). */
export const request = obj<TeamRequest>({
  id: text,
  kind: word(),
  title: text,
  context: text,
  document: maybe(text),
  from: text,
  to: maybe(text),
  createdAt: text,
  issue: maybe(text),
  blocks: list(text),
  options: list(option),
  thread: maybe(list(message)),
  explanation: maybe(explanation),
  answerWith: obj({ kind: word(), target: text }),
  waiting: maybe(word()),
  via: maybe(text),
})

const workItem = obj<Of<TeamView['work']>>({
  ref: text,
  title: text,
  status: word(),
  assignee: maybe(text),
  blocked: maybe(obj({ reason: word(), since: text })),
  epic: maybe(text),
  points: maybe(count),
  eta: maybe(obj({ p50: text, p80: text, basis: text, isOverBudget: flag })),
  workType: maybe(word()),
  doneAt: maybe(text),
  parents: maybe(
    list(
      obj({
        ref: text,
        title: text,
        status: maybe(word()),
        assignee: maybe(text),
        priority: maybe(word()),
        effectivePriority: maybe(word()),
        children: maybe(obj({ total: count, done: count })),
      }),
    ),
  ),
  priority: maybe(word()),
  effectivePriority: maybe(word()),
})

const epic = obj<Of<TeamView['epics']>>({
  ref: text,
  title: text,
  total: count,
  done: count,
  doing: count,
  remainingPoints: count,
  blocked: list(obj({ reason: word(), count })),
  forecast: maybe(obj({ days: count, at: text })),
  doneAt: maybe(text),
  basis: text,
})

const needingIssue = obj<NonNullable<TeamView['needsMembers']>['issues'][number]>({ ref: text, priority: maybe(text), waitedHours: count })

const view = obj<TeamView>({
  org: text,
  team: text,
  label: text,
  generatedAt: text,
  people: list(person),
  requests: list(request),
  work: list(workItem),
  epics: list(epic),
  needsMembers: maybe(obj({ since: text, issues: list(needingIssue) })),
})

const snapshot = obj<TeamSnapshot>({
  view,
  viewer: maybe(text),
  mine: list(text),
  changed: maybe(list(text)),
  waitingOnViewer: list(text),
  relayedFor: maybe(dict(text)),
  agentParties: maybe(list(obj({ name: text, id: text }))),
  personParties: maybe(list(obj({ name: text, id: text }))),
  ruleRequests: maybe(list(text)),
  held: maybe(dict(obj<RequestHold>({ at: text, until: maybe(text), claimedClient: maybe(text) }))),
  inTalk: maybe(dict(obj<RequestInTalk>({ repliedAt: maybe(text), isUnread: flag }))),
  source: tagged('kind', { replica: obj({ fetchedAt: maybe(text), triedAt: text, error: maybe(text) }) }),
})

export const readTeamSnapshot = reading(snapshot, 'team view')
