import '@/i18n/areas/chatState'
import { useCallback, useEffect, useState } from 'react'
import { useApi } from '@/api/context'
import { meQuery } from '@/api/queries'
import { SignInExpiredError } from '@/api/session'
import { writeFailureText } from '@/api/writeFailure'
import { CannotSignError, SignatureFailedError } from '@/entities/device-key'
import { MAX_MESSAGE_CHARACTERS, messageTextProblem } from '@/shared/messageText'
import { draftOf, withDraft, withoutDraft, useStoredDrafts, type DraftStorage } from '@/entities/draft'
import { useI18n } from '@/i18n'
import { withoutHidden } from '@/shared/printable'
import { completeOf, useRead } from '@/shared/reading'
import { isSendKey, sendKeyOf } from '@/shared/sendKey'
import { PlainButton } from '@/shared/ui/plain-button'
import { WriteBox, WriteField, WriteSend } from '@/shared/ui/write-box'
import { stopListening, useSpokenCursor, useTextAtPress } from '@/shared/voice'
import { CannotSignNote } from './CannotSignNote'
import { ComposerMic } from './ComposerMic'
import type { VoicePreview } from './ComposerVoice'
import { DockNotice, SignIn } from './DockNotice'
import { CustodyNotice } from './states/CustodyNotice'
import { useMessageSending } from './Sending'
import { onWriteAgain } from '../model/writeAgain'
import './dock.css'
import '@/i18n/areas/talk'

interface Props {
  org: string
  team: string
  talkWith: string
  label: string
}

function useDraft({ org, team, talkWith }: Props) {
  const key = `talk:${org}:${team}:${talkWith}`
  const account = completeOf(useRead(meQuery(useApi())))?.account.id
  const [drafts, setDrafts, storage] = useStoredDrafts(account)
  const text = draftOf(drafts, key).text
  const cursor = useSpokenCursor(text, key)
  const field = cursor.ref
  const change = (value: string) => setDrafts((now) => withDraft(now, key, { text: value }))
  const clearSent = (sent: string) => setDrafts((now) => draftOf(now, key).text === sent ? withoutDraft(now, key) : now)
  const putBack = useCallback(
    (words: string) => {
      setDrafts((now) => {
        const current = draftOf(now, key).text
        return withDraft(now, key, { text: current.trim() === '' ? words : `${words}\n\n${current}` })
      })
    },
    [key, setDrafts],
  )
  useEffect(
    () =>
      onWriteAgain((again) => {
        if (again.org !== org || again.team !== team || again.talkWith !== talkWith) return false
        putBack(again.text)
        field.current?.focus()
        return true
      }),
    [org, team, talkWith, putBack],
  )

  return { key, text, change, clearSent, storage, cursor }
}

type Draft = ReturnType<typeof useDraft>

function DraftNotice({ text, storage }: { text: string; storage: DraftStorage }) {
  const { t } = useI18n()
  if (text !== '' && !storage.isKept) return <DockNotice isTrouble role="status" what={t.chatState.draft} why={t.desk.draftNotKept} />
  if (text === '' && storage.isUnreadable) return <DockNotice isTrouble role="status" what={t.chatState.unreadable} why={t.desk.draftUnreadable} />
  return null
}

function SigningNotice({ org, shown, submit }: { org: string; shown: string; submit: (text: string) => Promise<void> }) {
  const { t } = useI18n()
  const { signing, failed, isPaused, canSign, send } = useMessageSending()
  const { textAtClick, ...press } = useTextAtPress(shown)
  if (isPaused || failed?.error instanceof SignInExpiredError) {
    return <DockNotice what={t.chatState.signedOut} why={t.app.signInExpired.message} isTrouble><SignIn /></DockNotice>
  }
  if (signing !== 'ready' || failed?.error instanceof CannotSignError) {
    return <CannotSignNote signing={failed?.error instanceof CannotSignError ? failed.error.reason : signing} org={org} />
  }
  if (!failed) return null
  const why = failed.error instanceof SignatureFailedError ? undefined : writeFailureText(t, t.talk.composer.notSent, failed.error)
  return (
    <DockNotice what={t.chatState.signature} why={why} isTrouble>
      <PlainButton look="outline" disabled={!canSign} {...press} onClick={(event) => {
        const text = textAtClick(event)
        if (failed.attempt.fromDraft) void submit(text)
        else void send(failed.attempt)
      }}>{t.chatState.sendAgain}</PlainButton>
    </DockNotice>
  )
}

function TextNotice({ text, change }: Pick<Draft, 'text' | 'change'>) {
  const { t, fmt } = useI18n()
  const problem = messageTextProblem(text)
  const words = t.talk.composer
  if (problem === 'tooLong') {
    const over = [...text.trim()].length - MAX_MESSAGE_CHARACTERS
    return <DockNotice what={t.chatState.shorter(fmt.integer(over))} why={words.tooLong(fmt.integer(MAX_MESSAGE_CHARACTERS))} isTrouble />
  }
  if (problem !== 'hidden') return null
  return (
    <DockNotice what={t.chatState.hidden} why={words.hidden} isTrouble>
      <PlainButton look="outline" onClick={() => { stopListening(); change(withoutHidden(text)) }}>{t.chatState.remove}</PlainButton>
    </DockNotice>
  )
}

export function Composer(props: Props) {
  const draft = useDraft(props)
  const { note, teamLabel } = useMessageSending()
  return (
    <>
      {note === undefined ? null : <CustodyNotice note={note} team={teamLabel} />}
      {note === undefined || note.kind === 'generic' ? <Writing key={draft.key} draft={draft} {...props} /> : null}
    </>
  )
}

function Writing({ org, label, draft }: Props & { draft: Draft }) {
  const { t, fmt } = useI18n()
  const { text, cursor, change, clearSent, storage } = draft
  const { canSign, isSigning, send } = useMessageSending()
  const [preview, setPreview] = useState<VoicePreview>()
  const [notice, setNotice] = useState<HTMLDivElement | null>(null)
  const words = t.talk.composer
  const [editing, setEditing] = useState(false)
  // Only preview a guess while the keyboard is away. Focusing restores the editable draft before typing.
  const shown = editing || !preview ? text : cursor.preview(preview.interim, preview.language)
  const remaining = MAX_MESSAGE_CHARACTERS - [...shown.trim()].length
  const problem = messageTextProblem(shown)
  const { textAtClick, ...press } = useTextAtPress(shown)
  const submit = async (submitted = shown) => {
    if (!canSign || messageTextProblem(submitted) !== null) return
    if (submitted !== text) change(submitted)
    if (await send({ text: submitted, fromDraft: true })) clearSent(submitted)
    cursor.ref.current?.focus()
  }
  return (
    <form className="talk-composer" onSubmit={(event) => { event.preventDefault(); void submit() }}>
      <SigningNotice org={org} shown={shown} submit={submit} />
      <div ref={setNotice} className="talk-composer-note" />
      <DraftNotice text={text} storage={storage} />
      <div id="talk-composer-note" className="talk-composer-note"><TextNotice text={shown} change={change} /></div>
      <WriteBox
        onKeyDown={(event) => {
          // The notice of the microphone is drawn above the box, and React hands its keys on to here.
          if (!isSendKey(event.nativeEvent) || !event.currentTarget.contains(event.target as Node)) return
          event.preventDefault()
          // A key held down repeats itself: that is no second press.
          if (!event.repeat) void submit()
        }}
        voice={<ComposerMic place={draft.key} onWords={(words, language) => change(cursor.put(words, language))} onInterim={setPreview} notice={notice} />}
        send={<WriteSend type="submit" label={isSigning ? words.sending : words.sendWith(sendKeyOf())} disabled={!canSign || problem !== null} aria-busy={isSigning} {...press} onClick={(event) => { event.preventDefault(); void submit(textAtClick(event)) }} />}
      >
        <WriteField
          ref={cursor.ref}
          aria-label={words.field(label)}
          placeholder={preview?.listening ? t.chatState.speak : words.field(label)}
          value={shown}
          onFocus={() => setEditing(true)}
          onBlur={() => setEditing(false)}
          onChange={(event) => { cursor.onTyped(event.target.selectionStart); change(event.target.value) }}
          onSelect={cursor.onSelect}
          aria-invalid={problem === 'tooLong' || problem === 'hidden'}
          aria-describedby="talk-composer-note"
        />
      </WriteBox>
      {remaining >= 0 && remaining <= 400 ? <span className="muted talk-count">{t.chatState.left(fmt.integer(remaining))}</span> : null}
    </form>
  )
}
