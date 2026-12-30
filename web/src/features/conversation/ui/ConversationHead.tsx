import { Link } from '@tanstack/react-router'
import type { ConversationAnswer, ShownAgent } from '@/api/conversationAnswers'
import { Way, WhoCard, WhoFace } from '@/entities/participant'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { presenceOf } from '../model/presence'
import './conversation.css'
import '@/i18n/areas/talk'

interface Props {
  /** Of the conversation as it was read, or of the agent as the list has it while it is not. */
  conversation: Pick<ShownAgent, 'label' | 'teamLabel' | 'state' | 'talkWith'> | ConversationAnswer
  member: ShownAgent['orgAgent']
  org: string
  team: string
  /** Where the agent's team is in the org, from the top down to the team. None where that is not known: the head then names the team. */
  way: readonly string[] | undefined
}

/** Whom the conversation is with: the face with its state, the name, what the agent is doing and where it is. */
export function ConversationHead({ conversation, member, org, team, way }: Props) {
  const { t } = useI18n()
  const state = presenceOf(conversation.state)
  return (
    <header className="talk-head">
      {/* The button of the name is stretched over all of this, and the card stands under it. */}
      <div className="talk-head-who" data-hover-card-name="">
        <WhoFace who={{ name: conversation.label, kind: 'agent' }} size="md" state={state} />
        <div className="talk-head-text">
          <h1>
            <WhoCard isPressed side="bottom" who={{ name: conversation.label, kind: 'agent', org, team, teamLabel: conversation.teamLabel, member, state, talkWith: conversation.talkWith }}>
              {conversation.label}
            </WhoCard>
          </h1>
          <span className="talk-facts">
            {way === undefined ? <span className="talk-place" title={t.talk.team(conversation.teamLabel)}>{t.talk.team(conversation.teamLabel)}</span> : <Way way={way} />}
            {state === undefined ? null : <span className="talk-state" data-state={state}>{t.talk.states[state]}</span>}
          </span>
        </div>
      </div>
      <Link className="icon-button" to="/org/{-$org}/{-$unit}" params={{ org, unit: team }} title={t.talk.seeInOrg} aria-label={t.talk.seeInOrg}>
        <Icon name="org" />
      </Link>
    </header>
  )
}
