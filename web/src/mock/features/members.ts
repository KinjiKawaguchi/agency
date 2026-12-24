import sample from '../../../../testdata/client/org-members.json' with { type: 'json' }
import type { ClaimList, WaitingClaim } from '../../api/calls/seatClaims.ts'
import type { OrgMembers, RootChangeRef } from '../../api/clientApi.ts'
import { failure, json, type Answer, type FeatureContext, type MockFeature } from './feature.ts'

/** The owner's list of an org's members, their devices and open seats (`GET /api/orgs/{org}/members`): the node's own sample for the org it describes. */
export interface MembersOptions {
  /** A node that serves the members to its owner and lists the `members` capability; otherwise the route answers 404. */
  members?: boolean
  /** The claim routes of the owner (docs/protocol.md, "Claim link"), with `members`: nobody waits, or one person does for the sample's open seat. Without it they are not there. */
  claims?: 'none' | 'waiting'
  /** The root key asks for its owner's presence: a confirmation is held (202) and the claim goes on waiting. */
  claimsHeld?: boolean
}

const PATH = /^\/api\/orgs\/([^/]+)\/members$/
const LINK_PATH = /^\/api\/orgs\/([^/]+)\/seats\/([^/]+)\/claim-link$/
const CLAIMS_PATH = '/api/claims'
const ANSWER_PATH = /^\/api\/claims\/([^/]+)\/(confirm|reject)$/

/** The members of an org as the sample says them, or nothing for an org the sample does not describe. */
export const membersOf = (org: string): OrgMembers | undefined => (org === sample.org ? (sample as OrgMembers) : undefined)

const seat = sample.seats[0] as (typeof sample.seats)[number]

export const WAITING_CLAIM: WaitingClaim = {
  id: `${sample.org}.${seat.id}`,
  org: sample.org,
  seat: seat.id,
  seatLabel: seat.label,
  deviceLabel: 'Firefox on Windows',
  pairingCode: '3f2a-9c01-77be',
  redeemedAt: '2026-11-20T09:00:00Z',
}

/** The held change a confirmation of `claim` becomes where the root key asks for its owner: what the node then lists among the org's. */
export const heldConfirmationOf = (claim: WaitingClaim): RootChangeRef => ({
  id: `held-${claim.seat}`,
  org: claim.org,
  kind: 'claimSeat',
  member: claim.seat,
  label: claim.seatLabel,
  device: `d-${claim.pairingCode.replaceAll('-', '')}`,
  what: `host seat ${claim.seat} as a member`,
  receivedAt: claim.redeemedAt,
})

/** The claim routes over the claims that wait, which a confirm or a refusal takes away, and the confirmations held for the root key. */
function claimRoutes(waiting: readonly WaitingClaim[], isHeld: boolean) {
  let claims = waiting
  let held: readonly RootChangeRef[] = []
  const answer = async (request: Request, url: URL, context: FeatureContext): Promise<Response | undefined> => {
    if (request.method === 'GET') return url.pathname === CLAIMS_PATH ? json({ claims: [...claims] } satisfies ClaimList) : undefined
    const linked = LINK_PATH.exec(url.pathname)
    const answered = ANSWER_PATH.exec(url.pathname)
    if (request.method !== 'POST' || (linked === null && answered === null)) return undefined
    const write = await context.readWrite(request)
    if (write instanceof Response) return write
    const given = write.body as { email?: string; pairingCode?: string }
    if (linked !== null) {
      if (given.email === undefined || !given.email.includes('@')) return json({ error: 'That is not an email address.', code: 'invalid' }, 400)
      return json({ link: 'https://acme.example/claim#code=made-up-code', email: given.email, localOnly: false })
    }
    const claim = claims.find((one) => one.id === decodeURIComponent(answered?.[1] ?? ''))
    if (claim === undefined) return failure(404, 'no such claim')
    if (answered?.[2] === 'confirm') {
      if (given.pairingCode !== claim.pairingCode) return failure(409, 'That is not the pairing code of the claim.')
      if (isHeld) {
        held = [...held.filter((one) => one.member !== claim.seat), heldConfirmationOf(claim)]
        return json({ pending: 'made-up-handle', message: 'Held for the root key.' }, 202)
      }
    }
    claims = claims.filter((one) => one !== claim)
    held = held.filter((one) => one.member !== claim.seat)
    return answered?.[2] === 'confirm' ? json({ org: claim.org, seat: claim.seat, version: 2 }) : new Response(null, { status: 204 })
  }
  return { answer, held: () => held }
}

function membersRoutes(options: MembersOptions): Answer {
  const claimed = options.claims === undefined ? undefined : claimRoutes(options.claims === 'waiting' ? [WAITING_CLAIM] : [], options.claimsHeld === true)
  return async (request, url, context) => {
    const matched = PATH.exec(url.pathname)
    if (matched === null || request.method !== 'GET') return claimed?.answer(request, url, context)
    const members = membersOf(matched[1] ?? '')
    if (members === undefined) return failure(404, 'No such organization.')
    const held = claimed?.held() ?? []
    return json(held.length === 0 ? members : { ...members, held: [...(members.held ?? []), ...held] })
  }
}

export const membersFeature: MockFeature<MembersOptions, MembersOptions> = {
  capability: 'members',
  select: (options) => (options.members === true ? membersRoutes(options) : undefined),
  isOwnerRoute: (pathname) => PATH.test(pathname) || LINK_PATH.test(pathname) || pathname === CLAIMS_PATH || ANSWER_PATH.test(pathname),
  fromQuery: (query) => (query?.get('members') === '1' ? { members: true, ...(query.get('claims') === 'waiting' ? { claims: 'waiting' as const } : {}) } : {}),
  toQuery: ({ members, claims }) => (members === true ? [['members', '1'], ...(claims === 'waiting' ? [['claims', 'waiting'] as [string, string]] : [])] : []),
}
