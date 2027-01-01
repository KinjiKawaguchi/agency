import '@/i18n/areas/requestText'
import '@/i18n/areas/oneByOne'
import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent as Press, type ReactNode } from 'react'
import { charactersOver } from '@/shared/messageText'
import type { Draft } from '@/entities/draft'
import { AnswerDraftNotice, AnswerLimitNotice } from '../decide/AnswerNotices'
import type { DeskItem } from '@/entities/request'
import '@/i18n/areas/pagePlaces'
import '@/i18n/areas/requestParts'
import { useI18n } from '@/i18n'
import { Icon } from '@/icons/Icon'
import { isSendKey } from '@/shared/sendKey'
import { PlainButton } from '@/shared/ui/plain-button'
import { Textarea } from '@/shared/ui/textarea'
import { isRepliedTo } from '../../model/kinds'
import { sentTextOf } from '../../model/placedComment'
import { actionsOf } from '../decide/actions'
import { DraftPlace } from '../decide/PlacePicker'
import type { DockActs } from '../request/InboxItem'
import { choiceOf, standingOf, type Choice } from './choice'
import { isSomethingOver, isTyping } from './useRunKeys'
import './dock.css'

/** Long enough to see which option was pressed, in ms. */
const SEEN_MS = 240

interface DockProps extends DockActs {
  /** The viewer: an option is the answer of the account that pressed it. */
  account: string
  item: DeskItem
  draft: Draft
  /** Nothing is sent now: this device cannot sign, or what was read has been replaced. */
  isOff: boolean
  onChange: (change: Partial<Draft>) => void
  onAnswer: (draft: Draft) => void
  onSkip: (() => void) | undefined
}

/** An option pressed is drawn as pressed for a moment, and then it is the answer. */
function usePressed(account: string, item: DeskItem, draft: Draft, isOff: boolean, onAnswer: DockProps['onAnswer']): [string | undefined, (choice: string) => void] {
  const [pressed, setPressed] = useState<Choice>()
  const latest = useRef({ account, item, isOff, onAnswer })
  useLayoutEffect(() => {
    latest.current = { account, item, isOff, onAnswer }
  })
  useEffect(() => {
    if (pressed === undefined) return undefined
    const timer = setTimeout(() => {
      setPressed(undefined)
      const current = latest.current
      if (!current.isOff && pressed.account === current.account && standingOf(pressed, [current.item]) === 'same') current.onAnswer(pressed.draft)
    }, SEEN_MS)
    return () => clearTimeout(timer)
  }, [pressed])
  const press = (choice: string): void => setPressed((now) => now ?? choiceOf(item, { ...draft, choice }, account))
  return [pressed?.draft.choice ?? undefined, press]
}

/** The keys 1 to 9 press the options, unless something is typed or lies over the screen. */
function useNumbers(press: (place: number) => void): void {
  const latest = useRef(press)
  useEffect(() => {
    latest.current = press
  })
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.defaultPrevented || event.repeat || event.metaKey || event.ctrlKey || event.altKey || !/^[1-9]$/.test(event.key)) return
      if (isTyping(event.target) || isSomethingOver(document.querySelector<HTMLElement>('.run'))) return
      latest.current(Number(event.key) - 1)
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [])
}

/** The options, each a button that decides. */
function Options({ item, pressed, isOff, recommendedByPage, onPress }: { item: DeskItem; pressed: string | undefined; isOff: boolean; recommendedByPage: string | undefined; onPress: (key: string) => void }) {
  const { t } = useI18n()
  return (
    <div className="dock-options" role="group" aria-label={t.oneByOne.options}>
      {item.request.options.map((option, place) => (
        <PlainButton key={option.key} look="bare" className="dock-option" data-pressed={pressed === option.key ? '' : undefined} data-left={pressed !== undefined && pressed !== option.key ? '' : undefined} disabled={isOff} onClick={() => onPress(option.key)}>
          <kbd>{pressed === option.key ? <Icon name="check" /> : place + 1}</kbd>
          <span className="dock-option-body">
            <b>
              {option.text}
              {option.isRecommended ? <em>{t.requestParts.recommended}</em> : null}
              {option.key === recommendedByPage ? <em>{t.pagePlaces.recommendsMark}</em> : null}
            </b>
            {option.detail === undefined ? null : <small>{option.detail}</small>}
          </span>
        </PlainButton>
      ))}
    </div>
  )
}

function NoteToggle({ isNoted, onToggle }: { isNoted: boolean; onToggle: () => void }) {
  const { t } = useI18n()
  return (
    <PlainButton look="ghost" className="dock-add" aria-expanded={isNoted} onClick={onToggle}>
      <Icon name="edit" />
      <span>{isNoted ? t.oneByOne.dropNote : t.oneByOne.addNote}</span>
    </PlainButton>
  )
}

function useNote(hasOptions: boolean, draft: Draft, onChange: DockProps['onChange']) {
  const [isNoteAsked, setNoteAsked] = useState(false)
  // Words already written go with an option, so they stay in sight.
  const isNoted = hasOptions && (isNoteAsked || draft.text !== '')
  const toggleNote = (): void => {
    if (isNoted) onChange({ text: '' })
    setNoteAsked(!isNoted)
  }
  return { isNoteAsked, isNoted, toggleNote }
}

/** All that can be done with the open request, always in sight under what is read: a press on an option decides; a request without options is replied to in words. */
export function Dock({ account, item, draft, isOff, onChange, onAnswer, onSkip, talk, later, recommendedByPage }: DockProps) {
  const { t } = useI18n()
  const text = t.oneByOne
  const { options } = item.request
  const hasOptions = options.length > 0
  const over = charactersOver(sentTextOf(draft))
  const cannotSend = isOff || over > 0
  const { isNoteAsked, isNoted, toggleNote } = useNote(hasOptions, draft, onChange)
  const [pressed, press] = usePressed(account, item, draft, cannotSend, onAnswer)
  useNumbers((place) => {
    const option = options[place]
    if (option !== undefined && !cannotSend) press(option.key)
  })
  // A question among options can be replied to in words alone.
  const isInWords = !hasOptions || (isNoted && isRepliedTo(item.request.kind))
  const words: Draft = { ...draft, choice: null }
  const canReply = !cannotSend && actionsOf(item, words).isPrimaryReady
  const reply = (): void => (canReply ? onAnswer(words) : undefined)
  const onKey = (event: Press): void => {
    if (!isInWords || !isSendKey(event.nativeEvent)) return
    event.preventDefault()
    if (!event.repeat) reply()
  }
  return (
    <footer className="dock">
      {isNoted || !hasOptions ? (
        <div className="dock-words">
          {draft.place === undefined ? null : <DraftPlace place={draft.place} />}
          <Textarea autoFocus={isNoteAsked} rows={2} value={draft.text} aria-label={hasOptions ? text.note : text.reply} placeholder={hasOptions ? text.noteHint : text.reply} aria-invalid={over > 0} onChange={(event) => onChange({ text: event.target.value })} onKeyDown={onKey} />
          {isInWords ? (
            <PlainButton look="primary" disabled={!canReply} onClick={reply}>
              {text.sendReply}
            </PlainButton>
          ) : null}
        </div>
      ) : null}
      <AnswerDraftNotice hasText={draft.text !== ''} />
      <AnswerLimitNotice over={over} />
      {hasOptions ? <Options item={item} pressed={pressed} isOff={cannotSend} recommendedByPage={recommendedByPage} onPress={press} /> : null}
      <DockFoot talk={talk} later={later} onSkip={onSkip}>
        {hasOptions ? <NoteToggle isNoted={isNoted} onToggle={toggleNote} /> : null}
      </DockFoot>
    </footer>
  )
}

/** The foot of a change to approve. */
export const SignDock = ({ approve, onSkip }: { approve: ReactNode; onSkip: (() => void) | undefined }) => (
  <footer className="dock">
    <DockFoot onSkip={onSkip} act={approve} />
  </footer>
)

function DockFoot({ children, talk, later, onSkip, act }: { children?: ReactNode; talk?: ReactNode; later?: ReactNode; onSkip: (() => void) | undefined; act?: ReactNode }) {
  const { t } = useI18n()
  return (
    <div className="dock-foot">
      {children}
      {talk}
      <span className="dock-rest">
        {later}
        {onSkip === undefined ? null : (
          <PlainButton look="ghost" title={t.oneByOne.skipAbout} onClick={onSkip}>
            {t.oneByOne.skip}
            <kbd>→</kbd>
          </PlainButton>
        )}
        {act}
      </span>
    </div>
  )
}
