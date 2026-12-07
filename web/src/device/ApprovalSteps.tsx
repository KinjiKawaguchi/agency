import { useApi } from '../api/context'
import type { DeviceList } from '../api/clientApi'
import { aboutQuery, meQuery } from '../api/queries'
import { completeOf } from '../reading/reading'
import { useRead } from '../reading/useRead'
import { useI18n } from '../i18n'
import { Loading, Skeleton } from '../shared/Skeleton'
import { approvalOf, firstApproversOf, nodeCommandOf } from './approval'
import '../i18n/areas/devicesPage'

/** What to do next for a device that waits to be added: from which of the account's devices, or on the node's machine with which command. */
export function ApprovalSteps({ list, publicKey }: { list: DeviceList; publicKey: string }) {
  const { t } = useI18n()
  const api = useApi()
  const me = useRead(meQuery(api))
  const approval = approvalOf(list, publicKey)
  const text = t.devicesPage.approval
  // An org is named by its id until the node has said its label (or when it could not): the id is a name too, not a stand-in for a value.
  const labelOf = (org: string): string => completeOf(me)?.orgs.find((one) => one.id === org)?.label ?? org
  // Orgs are named only when the two ways differ between them.
  const isMixed = approval.deviceOrgs.length > 0 && approval.nodeOrgs.length > 0
  const where = (orgs: readonly string[]): string => (isMixed ? `${text.inOrgs(orgs.map(labelOf).join(', '))} ` : '')
  return (
    <div className="device-approval">
      <h3 className="sub-head">{text.title}</h3>
      <p className="device-why">{text.why}</p>
      {approval.deviceOrgs.length === 0 ? null : (
        <p className="device-way">
          {where(approval.deviceOrgs)}
          {text.fromDevices(approval.deviceLabels.join(', '))}
        </p>
      )}
      {approval.nodeOrgs.length === 0 ? null : <FirstDeviceWays list={list} orgs={approval.nodeOrgs} where={where(approval.nodeOrgs)} labelOf={labelOf} />}
      {approval.deviceOrgs.length === 0 ? null : <p className="muted">{text.notTerminal}</p>}
    </div>
  )
}

/**
 * The ways to approve a first device in `orgs`, where the account has none: from a phone that can (kept in hardware, in an
 * org whose root key this node holds, toward a node that lists `firstDeviceApproval`), and on the node's machine. Until the
 * node has said which root keys it holds, and, when the account has such a phone, what it offers, the region is loading: it
 * never names the machine as the only way before it knows.
 */
function FirstDeviceWays({ list, orgs, where, labelOf }: { list: DeviceList; orgs: readonly string[]; where: string; labelOf: (org: string) => string }) {
  const { t } = useI18n()
  const api = useApi()
  const me = useRead(meQuery(api))
  const account = completeOf(me)
  const candidates = account === undefined ? undefined : firstApproversOf(list, account.orgs.filter((org) => org.isRoot).map((org) => org.id))
  // The node is asked what it offers only for a phone that could approve: a guest (whose orgs' root keys are elsewhere) never asks it.
  const asksAbout = candidates !== undefined && candidates.length > 0
  const about = useRead({ ...aboutQuery(api), enabled: asksAbout })
  if (me.status === 'loading' || (asksAbout && about.status === 'loading')) return <Loading><Skeleton kind="line" /></Loading>
  const text = t.devicesPage.approval
  const command = nodeCommandOf(list)
  const offersFirst = completeOf(about)?.capabilities.includes('firstDeviceApproval') === true
  // A phone is named only from both answers; after a failed read the terminal is the one way given.
  const phones = asksAbout && offersFirst ? candidates : undefined
  const fromPhone = phones === undefined || phones.length === 0 ? undefined : text.fromPhone(phones.join(', '), orgs.map(labelOf).join(', '))
  const hasPhone = fromPhone !== undefined
  return (
    <>
      {hasPhone ? <p className="device-way">{where}{fromPhone}</p> : null}
      <div className="device-way">
        <p>
          {hasPhone ? null : where}
          {hasPhone ? text.onNodeToo : text.onNode}
        </p>
        <code className="device-command">{command ?? text.fallbackCommand}</code>
        <p className="muted">{command === undefined ? text.fallbackNote : hasPhone ? text.codeNote : text.onNodeNote}</p>
      </div>
    </>
  )
}
