import type { MouseEventHandler, ReactNode } from 'react'
import { NodesLine, useNodesBehind, useNodesSaid, type NodeBehind } from '@/entities/node/node-behind'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { IconButton } from '@/icons/IconButton'
import type { TeamsSaid } from '@/shared/useTeamsUnread'
import { Info } from '@/shared/ui/info'
import { NoticeList, NoticeThings } from '@/shared/ui/notice-list'
import { PlainButton } from '@/shared/ui/plain-button'
import '@/i18n/areas/inboxNotices'
import '@/i18n/areas/nodesBehind'
import '@/i18n/areas/unreadTeams'
import './notices.css'

export interface Unsent {
  unsent: number
  unknown: number
}

export interface NoticesProps {
  /** How many of the viewer's replies could not be sent, and of how many nobody can know if they took effect. */
  unsent: Unsent
  onShowUnsent: (kind: keyof Unsent) => void
  /** What is said of the teams that could not be read; nothing while every team is read. */
  teams: TeamsSaid | undefined
  /** Something graver stands over the page: there is room for one line. */
  isShort: boolean
}

interface Kind {
  key: string
  /** The kind as a line of the frame. */
  line: ReactNode
  /** The kind among others, in the card of the line that stands for them. */
  listed: ReactNode
}

function unsentKind(key: keyof Unsent, words: { said: string; show: string }, onShow: () => void): Kind {
  const act = (press: MouseEventHandler) => (
    <PlainButton look="outline" onClick={press}>
      {words.show}
    </PlainButton>
  )
  return {
    key,
    line: (
      <>
        <span className="inbox-notice-said"><Icon name="info" />{words.said}</span>
        {act(onShow)}
      </>
    ),
    listed: (
      <div className="inbox-notice-kind">
        <span className="inbox-notice-said">{words.said}</span>
        {/* The card lies over the row it leads to. It closes first, since it gives the focus back to its line as it does. */}
        {act((event) => {
          event.currentTarget.closest<HTMLElement>('[popover]')?.hidePopover()
          onShow()
        })}
      </div>
    ),
  }
}

function teamsKind({ title, things, reasons, readAgain }: TeamsSaid, words: { about: string; readAgain: string }): Kind {
  const again = <IconButton icon="refresh" label={words.readAgain} onClick={readAgain} />
  return {
    key: 'teams',
    line: (
      <>
        {things.length === 1 ? <Info said={title} label={words.about} isTrouble>{reasons}</Info> : <NoticeList said={title} label={words.about}><NoticeThings things={things} /></NoticeList>}
        <PlainButton look="outline" className="is-again" onClick={readAgain}>{words.readAgain}</PlainButton>
        {again}
      </>
    ),
    listed: (
      <>
        <div className="inbox-notice-kind"><span className="inbox-notice-said">{title}</span>{again}</div>
        <ul><NoticeThings things={things} /></ul>
      </>
    ),
  }
}

/** In words only: no person can make a node catch up from here. */
function NodesListed({ nodes }: { nodes: readonly NodeBehind[] }) {
  const words = useI18n().t.nodesBehind
  const { title, things } = useNodesSaid(nodes)
  return (
    <>
      <div className="inbox-notice-kind"><span className="inbox-notice-said">{title}</span></div>
      <ul><NoticeThings things={things} /></ul>
      <p className="notice-why">{things.length === 1 ? words.untilOne : words.until}</p>
    </>
  )
}

/** Every kind of thing that went wrong in one frame, whatever their number: at most two lines, and the kinds there is no room for behind the last one. */
export function NoticesFrame({ unsent, onShowUnsent, teams, isShort }: NoticesProps) {
  const { t } = useI18n()
  const words = t.inboxNotices
  const nodes = useNodesBehind()
  const kinds = [
    ...(['unsent', 'unknown'] as const).flatMap((kind) => (unsent[kind] === 0 ? [] : [unsentKind(kind, { said: words[kind](unsent[kind]), show: words.show }, () => onShowUnsent(kind))])),
    ...(teams === undefined ? [] : [teamsKind(teams, t.unreadTeams)]),
    ...(nodes.length === 0 ? [] : [{ key: 'nodes', line: <NodesLine nodes={nodes} />, listed: <NodesListed nodes={nodes} /> }]),
  ]
  if (kinds.length === 0) return null
  // What there is no room for stands behind the last line, which then says how many kinds that are.
  const room = isShort ? 1 : 2
  const shown = kinds.length <= room ? kinds : kinds.slice(0, room - 1)
  const folded = kinds.slice(shown.length)
  return (
    <div className="inbox-notices" role="status">
      {shown.map(({ key, line }) => <div key={key} className="inbox-notice" data-kind={key}>{line}</div>)}
      {folded.length === 0 ? null : (
        <div className="inbox-notice">
          <NoticeList said={shown.length === 0 ? words.kinds(folded.length) : words.moreKinds(folded.length)} label={words.about}>{folded.map(({ key, listed }) => <li key={key}>{listed}</li>)}</NoticeList>
        </div>
      )}
    </div>
  )
}
