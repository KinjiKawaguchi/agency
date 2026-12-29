import type { ReactNode } from 'react'
import { useApi } from '@/api/context'
import type { DeviceList } from '@/api/clientApi'
import { aboutQuery, meQuery } from '@/api/queries'
import { approvalOf, firstApproversOf, nodeCommandOf } from '@/device/approval'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { completeOf } from '@/reading/reading'
import { useRead } from '@/reading/useRead'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { Alert, AlertDescription } from '@/shared/ui/alert'
import { Command } from '@/shared/ui/command'
import { Info } from '@/shared/ui/info'
import type { Signer } from './ApprovingPicture'
import { LoadedPicture } from './LoadedPicture'
import { PairingCode } from './PairingCode'
import '@/i18n/areas/devicesPage'
import '@/i18n/areas/settingsSigners'

/** The one of the account's devices the picture is drawn with: it stands for all that are named beside it. */
function pictured(list: DeviceList, label: string | undefined): Signer {
  const device = list.orgs.flatMap((org) => org.devices).find((one) => one.label === label)
  return { name: label, shape: device?.custody === 'hardware' ? 'phone' : 'browser' }
}

/** What to do next for a device that waits to be added: from which of the account's devices, or on the node's machine with which command; then the code to compare, and what a code that differs means. */
export function ApprovalSteps({ list, publicKey, code }: { list: DeviceList; publicKey: string; code: string }) {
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
  // Show the real code after the picture (whose code is an example) and in the terminal comparison step.
  const theCode = <PairingCode code={code} label={t.devicesPage.codeLabel} />
  return (
    <>
      {approval.deviceOrgs.length === 0 ? null : (
        <>
          <LoadedPicture asks={{ shape: 'browser' }} agrees={pictured(list, approval.deviceLabels[0])} />
          <p>
            <span>
              {where(approval.deviceOrgs)}
              {text.fromDevices(approval.deviceLabels)}
            </span>{' '}
            <Info label={t.settingsSigners.aboutTerminal}>{text.notTerminal}</Info>
          </p>
        </>
      )}
      {approval.nodeOrgs.length === 0 ? theCode : <FirstDeviceWays list={list} orgs={approval.nodeOrgs} where={where(approval.nodeOrgs)} labelOf={labelOf} isPictured={approval.deviceOrgs.length > 0} code={theCode} />}
      <Alert>
        <Icon name="info" />
        <AlertDescription>{text.why}</AlertDescription>
      </Alert>
    </>
  )
}

/**
 * The ways to approve a first device in `orgs`, where the account has none: from a phone that can (kept in hardware, in an
 * org whose root key this node holds, toward a node that lists `firstDeviceApproval`), and on the node's machine. Until the
 * node has said which root keys it holds, and, when the account has such a phone, what it offers, the region is loading: it
 * never names the machine as the only way before it knows.
 */
function FirstDeviceWays({ list, orgs, where, labelOf, isPictured, code }: { list: DeviceList; orgs: readonly string[]; where: string; labelOf: (org: string) => string; isPictured: boolean; code: ReactNode }) {
  const { t } = useI18n()
  const api = useApi()
  const me = useRead(meQuery(api))
  const account = completeOf(me)
  const candidates = account === undefined ? undefined : firstApproversOf(list, account.orgs.filter((org) => org.isRoot).map((org) => org.id))
  // The node is asked what it offers only for a phone that could approve: a guest (whose orgs' root keys are elsewhere) never asks it.
  const asksAbout = candidates !== undefined && candidates.length > 0
  const about = useRead({ ...aboutQuery(api), enabled: asksAbout })
  if (me.status === 'loading' || (asksAbout && about.status === 'loading')) return <>{code}<Loading><Skeleton kind="line" /></Loading></>
  const text = t.devicesPage.approval
  const command = nodeCommandOf(list)
  const offersFirst = completeOf(about)?.capabilities.includes('firstDeviceApproval') === true
  // A phone is named only from both answers; after a failed read the terminal is the one way given.
  const phones = asksAbout && offersFirst ? candidates : undefined
  const hasPhone = phones !== undefined && phones.length > 0
  const onlyNode = !hasPhone && account !== undefined && (!asksAbout || about.status === 'complete')
  return (
    <>
      {hasPhone && !isPictured ? <LoadedPicture asks={{ shape: 'browser' }} agrees={{ name: phones[0], shape: 'phone' }} /> : null}
      {hasPhone ? (
        <p>{where}{text.fromPhone(phones)} <Info label={t.settingsSigners.whyRootToo}>{text.phoneDetail(orgs.map(labelOf).join(', '))}</Info></p>
      ) : null}
      {hasPhone || isPictured ? code : null}
      {hasPhone ? <p className="signers-why">{text.onNodeToo}</p> : null}
      <ol className="signers-steps">
        <li>
          <span>{hasPhone ? null : where}{text.onNode}</span>
          {onlyNode ? <Info label={t.settingsSigners.aboutTerminal}>{text.onlyNode}</Info> : null}
          <Command>{command ?? text.fallbackCommand}</Command>
          {command === undefined ? <p className="signers-why">{text.fallbackNote}</p> : null}
        </li>
        <li>{text.codeNote}{code}</li>
        <li>{text.onNodeNote}</li>
      </ol>
    </>
  )
}
