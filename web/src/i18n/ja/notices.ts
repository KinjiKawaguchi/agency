// The notices the app gives of what is new (requests, participants, blocked work, devices, decisions), and where they are sent.
import type { destinations as english } from '../en/notices'
import type { Messages } from '../en'

export const notices: Messages['notices'] = {
  // The words of the iPhone app's banner (apple/AgencyKit/Sources/AgencyModel/Wording/JaNews.swift), so both clients say the same.
  request: (count, title, team) => (count === 1 ? `${team}: 「${title}」があなたを待っています` : `${count} 件のリクエストがあなたを待っています`),
  participant: (count, label) => (count === 1 ? `${label} があなたの返事を待っています` : `メンバー ${count} 人があなたの返事を待っています`),
  blockedReasons: {
    needsDecision: '返信待ち',
    external: '外部の対応待ち',
    waitingOnPrevious: '先行する仕事待ち',
    timeOrEquipment: '時間か機材待ち',
  },
  blocked: (count, title, team, reason) => (count === 1 ? `${team}: 「${title}」が止まりました${reason === undefined ? '' : ` (${reason})`}` : `${count} 件の仕事が止まりました`),
  aDevice: 'ブラウザやアプリ',
  device: (count, label) => (count === 1 ? `ブラウザやアプリ「${label}」が登録を待っています` : `${count} つのブラウザやアプリが登録を待っています`),
  decision: (state, count, title, reason) => {
    if (count > 1) return `${count} 件の決定に変化がありました`
    const named = title === '' ? '決定' : `「${title}」の決定`
    if (state === 'refused') return `${named}は断られました${reason === undefined ? '' : `: ${reason}`}`
    if (state === 'queued') return `${named}は、ノードが預かっていて、まだチームに渡っていません`
    return `${named}が${state === 'applied' ? '反映されました' : '届きました'}`
  },
  // AI エージェントの返信。プッシュ通知(PUSH_AGENT_REPLIED)と同じ言葉で言う。返信の本文は決して書かない。
  reply: (count, label) => (count === 1 ? `エージェント「${label}」が返信しました` : `エージェント ${count} 件が返信しました`),
  more: (count) => `ほかにも新しいことが ${count} 件あります。`,
  // The iPhone's words for a push whose titles are hidden (apple/Shared/ja.lproj), and the same for the kinds it has no push for.
  hidden: {
    request: 'あなたを待っているリクエストがあります',
    participant: 'メンバーがあなたの返事を待っています',
    blocked: '止まった仕事があります',
    device: 'ブラウザやアプリが登録を待っています',
    decisionRefused: '決定が断られました',
    reply: 'エージェントが返信しました',
  },
  devicesMark: (count) => `承認待ち ${count} 件`,
  devicesUnread: '承認待ちのブラウザとアプリは、まだ読めません。',
  joinsMark: (count) => `参加の承認待ち ${count} 件`,
  joinsUnread: '参加の承認待ちは、まだ読めません。',
  requestsMark: (count) => `返事待ち ${count} 件`,
  requestsUnread: 'あなたの返事を待っているリクエストは、まだ読めません。',
  newRepliesUnread: '新しい返信の数は、まだ読めません。',
  newRepliesJoin: '、',
}

// Android reads these labels from the source. The web renders its own settingsNotices.
export const destinations: typeof english = {
  title: '通知の送信先',
  lead: 'このノードが通知を送るブラウザとアプリの一覧です。ブラウザやアプリの登録を解除すると、そこへの通知は自動で止まります。どのブラウザやアプリにも紐づかない通知の登録は、ここで止めるか、そのブラウザやアプリで通知をオフにするまで残ります。',
  thisBrowser: 'このブラウザ',
  turnOffHere: 'このブラウザの通知をオフにする',
  loading: 'ノードに問い合わせています…',
  failed: (reason) => `通知の送信先を読めませんでした: ${reason}`,
  none: 'このノードは、どこにも通知を送っていません。',
  kinds: { browser: 'ブラウザ', app: 'iPhone / Mac のアプリ' },
  registered: (when) => `${when}に登録`,
  tiedTo: (label) => `${label} に紐づいています。`,
  tiedToNone: 'どのブラウザやアプリにも紐づいていません。止めるまで残ります。',
  tiedToGone: (id) => `すでに登録を解除されたブラウザやアプリ(${id})に紐づいています。`,
  stopFor: (label) => `${label}への通知を止める`,
  stop: '通知を止める',
  confirmTitle: (label) => `${label}への通知を止めますか?`,
  confirmBody: (label, when) => `${label}(${when}に通知を登録)は、このノードからの通知を受け取らなくなります。そのブラウザやアプリで通知がオンのまま Agency をまた開くと、通知はまた自動で登録されます。止め続けるには、そちらで通知をオフにするか、この画面でそのブラウザやアプリの署名の登録を解除してください。`,
  confirm: '通知を止める',
  cancel: 'キャンセル',
  stopping: '止めています…',
  stopped: (label) => `${label}への通知を止めました。`,
  stopFailed: '通知を止められませんでした。',
}
