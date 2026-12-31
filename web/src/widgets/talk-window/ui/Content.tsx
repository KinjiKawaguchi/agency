import type { Place, TalkAccess } from '@/entities/conversation'
import { ConversationPage } from '@/features/conversation'
import { OnDemandPart } from '@/shared/lib/loading'
import { agentList } from './parts'
import { ListShape } from './ListShape'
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
        <div className={isListed ? 'tw-body tw-list' : 'tw-body tw-talk'} key={isListed || place === null ? 'choice' : `${place.org}/${place.team}/${place.talkWith}`}>
          {isListed || place === null ? (
            <OnDemandPart source={agentList} shape={<ListShape />}>
              {(AgentList) => <AgentList access={access} current={agent} onChoose={(chosen) => pick({ org: chosen.org, team: chosen.team, talkWith: chosen.talkWith })} />}
            </OnDemandPart>
          ) : (
            <ConversationPage org={place.org} team={place.team} talkWith={place.talkWith} isInWindow />
          )}
        </div>
      )}
    </>
  )
}
