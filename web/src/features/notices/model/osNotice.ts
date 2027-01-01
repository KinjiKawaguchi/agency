import type { QueryClient } from '@tanstack/react-query'
import type { OrgChart } from '@/api/clientApi'
import type { Notice, NoticeTarget } from './present'
import { isOsNoticeOn } from '@/shared/osChoice'

const ICON = '/icons/icon-192.png'

/** An org's chart as far as a page has read it (`orgChartQuery`): nothing is read for a notice. */
export const readChartOf = (client: QueryClient) => (org: string): OrgChart | undefined => client.getQueryData<OrgChart>(['org-chart', org])

type Navigation =
  | { to: '/desk'; search: { item: string } }
  | { to: '/talk/$org/$team/$talkWith'; params: { org: string; team: string; talkWith: string } }
  | { to: '/org/{-$org}/{-$unit}'; params: { org: string; unit: string | undefined }; search: { person?: string } }
  | { to: '/desk' | '/devices' | '/talk' }

/** The page a target opens, as the router is told it: one request is opened on the desk by its key, and a member the chart has is opened on their page. */
export const navigationOf = (target: NoticeTarget, chartOf: (org: string) => OrgChart | undefined): Navigation => {
  if (target.to === '/desk' /* shown-ok(route): a path */ && target.item !== undefined) return { to: '/desk', search: { item: target.item } }
  if (target.to === '/org' /* shown-ok(route): a path */) return { to: '/org/{-$org}/{-$unit}', params: { org: target.org, unit: target.unit }, search: {} }
  if (target.to !== '/talk' /* shown-ok(route): a path */) return { to: target.to /* shown-ok(route): a path */ }
  const { member, conversation } = target
  const shown = member === undefined ? undefined : chartOf(member.org)?.members.find((one) => one.id === member.id)
  if (member !== undefined && shown !== undefined) return { to: '/org/{-$org}/{-$unit}', params: { org: member.org, unit: shown.unit }, search: { person: shown.id } }
  return conversation === undefined ? { to: '/talk' } : { to: '/talk/$org/$team/$talkWith', params: conversation }
}

/** Whether a notice should reach the operating system now: the viewer asked for it, and the page is not in front of them. */
export const shouldTellOs = (): boolean => isOsNoticeOn() && document.visibilityState === 'hidden'

/**
 * Shows a notice as a notification of the operating system, in the words the page's own notice has, or, when titles
 * may not leave the page, in the words with none (`plain`). A click brings
 * the tab to the front and opens what the notice leads to. Nothing about it leaves this browser.
 */
export function showOsNotice(notice: Notice, title: string, open: (target: NoticeTarget) => void, { isTitleShown }: { isTitleShown: boolean }): void {
  try {
    const shown = new Notification(title, { body: isTitleShown ? notice.message : notice.plain, icon: ICON, ...(notice.tag === undefined ? {} : { tag: notice.tag }) })
    shown.onclick = () => {
      window.focus()
      shown.close()
      open(notice.target)
    }
  } catch {
    // A browser that cannot make one from a page (an Android browser asks for a worker) throws; the page's own notice was still shown.
  }
}
