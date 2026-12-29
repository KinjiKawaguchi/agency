import type { Place, TalkAccess } from '@/entities/conversation'
import { ConversationPage } from '@/features/conversation'
import { onDemand, OnDemandPart } from '@/shared/lib/loading'
import { Loading, Skeleton } from '@/shared/Skeleton'
import { WindowHead } from './WindowHead'
import { closed, docked, floated, isSamePlace, minimized, reopened, type WindowState } from '../model/windowState'

export type Available = Extract<TalkAccess, { status: 'available' }>

export interface WindowProps {
  access: Available
  state: WindowState
  change: (how: (state: WindowState) => WindowState) => void
  isChoosing: boolean
  onChoosing: (isChoosing: boolean) => void
}

export interface FrameProps extends WindowProps {
  pick: (place: Place) => void
  /** The window was opened from the tab or from a button of a page (not found open when the page loaded), so the keyboard goes to it. */
  takesFocus: boolean
}

type ContentProps = FrameProps & Pick<Parameters<typeof WindowHead>[0], 'layout' | 'grip'>

// The list of agents is drawn only while one is being chosen, so the window does not wait for its files. They are asked for beside it, and a choice opened later finds them here.
const list = onDemand(() => import('@/features/conversation-list'))
void list.load().catch(() => undefined)

const listShape = (
  <Loading>
    <Skeleton />
    <Skeleton />
    <Skeleton />
  </Loading>
)

/**
 * What is in the window, whatever its shape: the head, and the conversation or the choice of one. Minimized, it is the head alone: the conversation is not on the screen, so nothing of it is
 * read.
 */
export function Content({ access, state, change, isChoosing, onChoosing, pick, layout, grip }: ContentProps) {
  const agent = access.list.agents.find((one) => isSamePlace(one, state.place))
  // With no conversation kept there is nothing to show but the choice.
  const isListed = isChoosing || state.place === null
  const isMinimized = state.presence === 'minimized'
  const place = state.place
  return (
    <>
      <WindowHead
        agent={agent}
        isChoosing={isListed}
        canGoBack={place !== null}
        isMinimized={isMinimized}
        layout={layout}
        grip={grip}
        onChoose={() => onChoosing(true)}
        onBack={() => onChoosing(false)}
        onLayout={() => change((now) => (now.layout === 'floating' ? docked(now) : floated(now)))}
        onMinimize={() => change(minimized)}
        onRestore={() => change(reopened)}
        onClose={() => {
          change(closed)
          onChoosing(false)
        }}
      />
      {isMinimized ? null : (
        // Each view scrolls from its own top: a conversation read to its end does not leave the choice scrolled to where that was.
        <div className="tw-body" key={isListed || place === null ? 'choice' : `${place.org}/${place.team}/${place.talkWith}`}>
          {isListed || place === null ? (
            <OnDemandPart source={list} shape={listShape}>
              {({ AgentList }) => <AgentList access={access} onChoose={(chosen) => pick({ org: chosen.org, team: chosen.team, talkWith: chosen.talkWith })} />}
            </OnDemandPart>
          ) : (
            <ConversationPage org={place.org} team={place.team} talkWith={place.talkWith} isInWindow />
          )}
        </div>
      )}
    </>
  )
}
