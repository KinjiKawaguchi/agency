import { Link } from '@tanstack/react-router'
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react'
import { SignInExpiredError } from '../api/session'
import { writeFailureText } from '../api/writeFailure'
import { CannotSignError, useSigningState } from '../device/useDecide'
import { MAX_MESSAGE_CHARACTERS, messageTextProblem } from '../device/messageText'
import { MISSING_ORGS_ID } from '../device/missingOrgs'
import { useOrgLabel } from '../device/orgLabel'
import { useSignMessage } from '../device/useSignMessage'
import { draftOf, withDraft, withoutDraft } from '../desk/drafts'
import { DraftStorageNote, DraftStorageProvider, useStoredDrafts } from '../desk/draftStorage'
import { useI18n } from '../i18n'
import { IconButton } from '../icons/IconButton'
import { isMessageIn, messageKey } from '../outbox/entry'
import { useOutbox } from '../outbox/OutboxProvider'
import { useToast } from '../shared/Toasts'
import { onWriteAgain } from './writeAgain'
import { spokenInto } from './voice/spokenInto'
import { useComposerVoice } from './voice/useComposerVoice'
import './talk.css'
import '../i18n/areas/talk'

interface Props {
  org: string
  team: string
  /** The agent's `talkWith`, as the node gave it. */
  talkWith: string
  /** The agent's label, as the owner sees it. */
  label: string
}

/** From this many characters on, the box says how many it holds of the most a message may: below it, nothing (the last 400 of the 4,000). */
const COUNT_FROM = 3_600

/** The key that sends with Enter, as this machine calls it: Command on an Apple one, Control on the others. */
const sendKeyOf = (): string => (/Mac|iPhone|iPad/.test(typeof navigator === 'undefined' ? '' : navigator.platform) ? '⌘' : 'Ctrl')

/** What a draft of a conversation is filed under, which no request's draft is. */
const draftKey = (org: string, team: string, talkWith: string): string => `talk:${org}:${team}:${talkWith}`

/**
 * Where the owner writes to an agent. The words are kept as a draft on the device (a reload keeps them), trimmed and checked as the node and the harness check
 * them before anything is signed, and signed by this device when the owner sends: Cmd or Ctrl and Enter, or the button. A plain Enter is a line break, and an Enter
 * that confirms a Japanese conversion (a key event inside a composition) never sends. What is signed is kept in the outbox until the node has it; a message that is
 * discarded comes back to the field.
 */
export function Composer({ org, team, talkWith, label }: Props) {
  const { t, fmt } = useI18n()
  const words = t.talk.composer
  const outbox = useOutbox()
  const toast = useToast()
  const sign = useSignMessage()
  const signing = useSigningState(org)
  const labelOf = useOrgLabel()
  const key = draftKey(org, team, talkWith)
  const [drafts, setDrafts, draftStorage] = useStoredDrafts()
  const [isSigning, setIsSigning] = useState(false)
  const field = useRef<HTMLTextAreaElement>(null)
  const text = draftOf(drafts, key).text
  // What was spoken goes into the field where the cursor is, as plain text: the same draft the owner types into, checked as typed words are, and sent only by the owner.
  const textNow = useRef(text)
  textNow.current = text
  const cursor = useRef(text.length)
  const cursorAfterWords = useRef<number | undefined>(undefined)
  const { recognition, choices, voice, press } = useComposerVoice((spoken, language) => {
    const placed = spokenInto(textNow.current, cursor.current, spoken, language)
    textNow.current = placed.text
    cursor.current = placed.cursor
    cursorAfterWords.current = placed.cursor
    setDrafts((now) => withDraft(now, key, { text: placed.text }))
  })
  // This composer is not remounted when the page shows another agent's conversation, and what is heard goes into the draft of the key it renders: so listening
  // stops with the conversation it was started in, and the cursor starts again at the end of the draft shown.
  useEffect(() => {
    voice.abort()
    cursor.current = textNow.current.length
  }, [key, voice.abort])
  // Why voice did not work is told as a notice, not under the field: typing goes on as it was.
  useEffect(() => {
    if (voice.problem !== undefined) toast(t.talk.voice.problems[voice.problem], 'error')
  }, [voice.problem, toast, t])
  useLayoutEffect(() => {
    if (cursorAfterWords.current === undefined) return
    field.current?.setSelectionRange(cursorAfterWords.current, cursorAfterWords.current)
    cursorAfterWords.current = undefined
  })
  // Words that come back to the field, in front of what is there: a message the owner gives up before the node took it (what was signed, not a copy of it), and the words
  // of a message the node holds as expired or refused, which the owner sends again as a new message.
  const putBack = useCallback(
    (words: string) => {
      setDrafts((now) => {
        const current = draftOf(now, key).text
        return withDraft(now, key, { text: current.trim() === '' ? words : `${words}\n\n${current}` })
      })
    },
    [key],
  )
  useEffect(
    () =>
      outbox.onDiscard((entry) => {
        if (isMessageIn(entry, org, team, talkWith)) putBack(entry.signed.body.text)
      }),
    [outbox, org, team, talkWith, putBack],
  )
  useEffect(
    () =>
      onWriteAgain((again) => {
        if (again.org !== org || again.team !== team || again.talkWith !== talkWith) return
        putBack(again.text)
        field.current?.focus()
      }),
    [org, team, talkWith, putBack],
  )

  const trimmed = text.trim()
  const problem = messageTextProblem(text)
  const used = [...trimmed].length
  const canSend = problem === null && !isSigning && signing === 'ready'

  const send = async (): Promise<void> => {
    if (!canSend) return
    // What is still being listened to is dropped, not sent: the owner sends what is in the field.
    voice.abort()
    setIsSigning(true)
    try {
      const signed = await sign({ org, team, to: talkWith, text: trimmed })
      // Signed and kept: the words leave the field at once, and the outbox sends them, as many times as it takes.
      outbox.enqueue({
        kind: 'message',
        id: signed.body.id,
        org,
        team,
        itemKey: messageKey(org, team, signed.body.id),
        itemTitle: words.messageTo(label),
        text: signed.body.text,
        draft: { text: signed.body.text, choice: null },
        signed,
        talkWith,
        agentLabel: label,
        createdAt: new Date().toISOString(),
        attempts: 0,
        phase: 'sending',
      })
      setDrafts((now) => withoutDraft(now, key))
    } catch (failure) {
      toast(failureOfSigning(t, failure), 'error')
    } finally {
      setIsSigning(false)
      field.current?.focus()
    }
  }

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>): void => {
    // A key event inside a composition confirms a conversion (keyCode 229 on some browsers); it is never a send.
    if (event.nativeEvent.isComposing || event.keyCode === 229) return
    if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
      event.preventDefault()
      void send()
    }
  }

  return (
    <form className="talk-composer" onSubmit={(event) => { event.preventDefault(); void send() }}>
      {signing === 'unsupported' ? <p className="muted talk-cannot">{words.cannotUnsupported}</p> : null}
      {signing === 'not-added' ? (
        <p className="muted talk-cannot">
          {words.cannotAddIn(labelOf(org))} <Link to="/settings" search={{ item: 'browsers' }} hash={MISSING_ORGS_ID}>{t.desk.paper.cannotSign.add}</Link>
        </p>
      ) : null}
      {voice.interim === '' ? null : (
        <p className="talk-interim" aria-live="polite">
          {voice.interim}
        </p>
      )}
      <div className="talk-composer-row">
        <textarea
          ref={field}
          className="talk-field"
          aria-label={words.field(label)}
          placeholder={words.placeholder(label)}
          rows={1}
          value={text}
          onChange={(event) => {
            cursor.current = event.target.selectionStart
            setDrafts((now) => withDraft(now, key, { text: event.target.value }))
          }}
          onSelect={(event) => {
            cursor.current = event.currentTarget.selectionStart
          }}
          onKeyDown={onKeyDown}
          aria-invalid={problem === 'tooLong' || problem === 'hidden'}
          aria-describedby="talk-composer-note"
        />
        {recognition === undefined ? null : <IconButton icon="mic" {...(choices.settings.isOff ? { label: t.talk.voice.offTitle } : {})} className={voice.state === 'listening' ? 'is-listening' : ''} aria-pressed={voice.state === 'listening'} disabled={voice.state === 'starting'} onClick={press} />}
        <IconButton icon="send" type="submit" className="talk-send" label={isSigning ? words.sending : words.sendWith(sendKeyOf())} disabled={!canSend} aria-busy={isSigning} />
      </div>
      <div className="talk-composer-row talk-composer-note" id="talk-composer-note">
        {used < COUNT_FROM ? null : <span className={`muted talk-count${problem === 'tooLong' ? ' is-over' : ''}`}>{words.count(fmt.integer(used), fmt.integer(MAX_MESSAGE_CHARACTERS))}</span>}
        {problem === 'tooLong' ? <span className="talk-problem" role="alert">{words.tooLong(fmt.integer(MAX_MESSAGE_CHARACTERS))}</span> : null}
        {problem === 'hidden' ? <span className="talk-problem" role="alert">{words.hidden}</span> : null}
      </div>
      <DraftStorageProvider value={draftStorage}>
        <DraftStorageNote hasText={text !== ''} />
      </DraftStorageProvider>
    </form>
  )
}

function failureOfSigning(t: ReturnType<typeof useI18n>['t'], failure: unknown): string {
  if (failure instanceof SignInExpiredError) return t.app.signInExpired.message
  if (failure instanceof CannotSignError) return failure.reason === 'unsupported' ? t.talk.composer.cannotUnsupported : t.talk.composer.cannotAdd
  return writeFailureText(t, t.talk.composer.notSent, failure)
}
