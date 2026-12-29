/**
 * The screens that show what each call reads: for each call of `SURFACES` (by name), the addresses of the app that ask for its path. `screens.test.tsx` checks that each address does ask for it,
 * so that a screen that stops reading a path is noticed here, and that a call with no address is named in `NOT_SHOWN`.
 */
export const SCREENS: Readonly<Record<string, readonly string[]>> = {
  me: ['/desk'],
  about: ['/desk'],
  teamSnapshot: ['/desk', '/org/acme/product'],
  decisions: ['/desk'],
  decision: ['/desk?item=decided%3A01010101010101010101010101010101'],
  devices: ['/settings?item=browsers'],
  conversations: ['/talk'],
  conversation: ['/talk/acme/app/lead'],
  orgTickets: ['/org/acme/product?tab=tasks'],
  orgChart: ['/org/acme/app'],
  orgDefinition: ['/org?page=plugins'],
  budget: ['/org/acme/app?tab=budget'],
  activity: ['/org/acme/app?person=app-lead'],
  timelines: ['/org/acme/app?person=app-lead'],
  metrics: ['/latency'],
  orgMembers: ['/org?page=members'],
  waitingClaims: ['/org?page=members', '/org?page=approvals'],
  orgHistory: ['/org?page=history'],
  orgConvergence: ['/org/acme/app'],
  outcomes: ['/org/acme/product?tab=goal'],
  readings: ['/org/acme/app?tab=goal'],
  unitReadings: ['/org/acme/product?tab=goal'],
  pushSubscriptions: ['/settings?item=notices'],
  pushTokens: ['/settings?item=notices'],
  plugins: ['/org?page=plugins'],
  orgPlugins: ['/org?page=plugins'],
  claimState: ['/claim/continue'],
}

/** The calls whose answer no address of the node's own screens draws in the test's setting, each with why. */
export const NOT_SHOWN: Readonly<Record<string, string>> = {
  claimLinkStatus: 'the mock node does not serve the invitation status. SeatDetails.test.tsx supplies a matching chart, seat and status to exercise the page',
  draftBase: 'Only pressing Change the organization asks for this, never opening an address.',
  numberHistory: 'opened by a click on a KPI of the goals tab, which an address does not say, and the mock node does not serve it',
  unitBudgets: 'the mock node does not serve it (a 404 is no access, which the budget tab hides): `unitBudgets.test.ts` and the budget page tests drive it with a client of their own',
  funding: 'the mock node does not serve it (a 404 is no access, which the budget tab hides): `fundingAnswers.test.ts` and the budget page tests drive it with a client of their own',
  progress: 'the mock node does not serve it (a 404 is no access, which the budget tab hides): `fundingAnswers.test.ts` and the budget page tests drive it with a client of their own',
  projectsProgress: 'drawn once the Projects button of the Tasks tab is pressed, which an address does not say: `ProjectsProgress.test.tsx` and `projectsProgressAnswers.test.ts` drive it',
  unitPlugins: 'no screen draws a unit’s plugin panels yet (the data layer of agency#3446 comes first): `unitPluginsAnswers.test.ts` drives the reader',
  kpiSources: 'read once the numbers of a new target are offered, which takes a node that lists `targetChanges` (the mock node does not): `GoalTabTargets.test.tsx` drives it, and the answer fuzz the reader',
  usage: 'no screen draws a team’s token use now (the owner took it off the budget tab, agency#3523): `usageAnswers` and the call tests drive the reader',
  heldApprovalTerms: 'read once the Approve here button of a held change is pressed, which an address does not say: `HeldApproval.test.tsx` drives it against the mock node, and `terms.property.test.ts` the reader',
  vapidKey: 'read only by Web Push when the browser offers it, which jsdom does not: `webPush.test.ts` and the notices tests drive it with a stand-in browser',
}
