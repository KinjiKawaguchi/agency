import type { MouseEvent } from 'react'
import type { ShownAgent } from '@/api/conversationAnswers'
import { useTalkWindow } from './talkWindowControl'

/**
 * What a link to the conversation with an agent is given. Where there is a window the conversation opens in it, and the page stays; a click that asks for another tab or window, and a page
 * that has no window, follow the link to the conversation's page.
 */
export function useTalkLink(agent: Pick<ShownAgent, 'org' | 'team' | 'talkWith'>) {
  const params = { org: agent.org, team: agent.team, talkWith: agent.talkWith }
  const window = useTalkWindow()
  const onClick = (event: MouseEvent<HTMLAnchorElement>): void => {
    if (window === null || event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return
    event.preventDefault()
    window.open(params)
  }
  return { to: '/talk/$org/$team/$talkWith', params, onClick } as const
}
