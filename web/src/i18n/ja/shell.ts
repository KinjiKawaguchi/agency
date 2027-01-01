// The frame of every screen: the app’s own messages, the menu, the settings, the person, the time, and what shows while a page loads.
import type { Messages } from '../en'

export const app: Messages['app'] = {
  name: 'Agency',
  loading: '読み込み中…',
  reasonCodes: {
    couldNotReach: 'このノードは、チームのノードから答えを得られませんでした。',
    refused: 'チームのノードがエラーを返しました。',
    notServed: 'チームのノードは、求めたものを提供していません。',
    badAnswer: 'チームのノードが返した答えは、使えませんでした。',
    notAsked: 'このノードは、まだチームのノードに問い合わせていません。',
    unknown: '理由は分かりません。',
  },
  notice: {
    copy: (when: string) => `${when} に読んだ内容`,
    unread: 'まだ読めていません',
    offline: 'ノードに接続できません',
  },
  unreachable: 'ノードに接続できません。少し待って、もう一度試してください。',
  refused: 'ノードは、答えを渡しませんでした。',
  couldNotAnswer: 'ノードがいま、答えを返せませんでした。少し待って、もう一度試してください。',
  writeForbidden: 'このノードでは、この操作は許されていません。',
  writeGone: '対象は、もうありません。開き直して、確かめてください。',
  writeTooLarge: '大きすぎて、ノードが受け取れません。小さくしてください。',
  writeBusy: 'ノードが、受け付ける速さを抑えています。少し待って、もう一度試してください。',
  writeNotAccepted: 'ノードが受け付けませんでした。',
  writeRefused: (reason: string) => `ノードが受け付けませんでした: 「${reason}」`,
  writeRefusal: {
    envelopeElsewhere: 'この決定は、送信先とは別の組織またはチームに向けたものでした。',
    envelopeExpired: 'この決定は、有効な時間の外にあります（古すぎるか、先すぎます）。',
    envelopeBeforeTeamHere: 'この決定は、チームがこのノードに来る前のものです。',
    newerDecisionApplied: 'このタスクには、より新しい優先度がすでに適用されています。',
    numberDateOutOfRange: '数値の日付が、今日から1日を超えて先か、10年を超えて前です。',
    budgetAboveLimit: '週次予算が、ノードの受け付ける上限を超えています。',
    observationsFull: 'この KPI は、すでに保持できる数の実績値を持っています。',
    budgetAlreadySet: 'このユニットの週次予算は、すでにその額です。',
    budgetNotSet: 'このユニットには、取り除く週次予算がありません。',
    kpiExists: 'その ID の KPI は、すでに組織にあります。',
    kpiUnchanged: 'この KPI は、すでにこの変更のとおりです。',
    kpiStillAimed: 'まだこの KPI に狙いを向けているチームがあります。',
    kpiStillTargeted: 'まだこの KPI を目標にしているユニットがあります。',
    kpiUnlisted: 'その KPI は、組織の一覧にありません。',
    planMissing: 'このチームには方針がないので、狙いもありません。',
    aimMissing: 'このチームには、その狙いはありません。',
    aimExists: 'このチームには、その狙いがすでにあります。',
    aimsFull: 'このチームは、すでに持てる数の狙いを持っています。',
    targetExists: 'このユニットには、その目標がすでにあります。',
    targetsFull: 'この組織は、すでに持てる数の目標を持っています。',
    targetMissing: 'このユニットには、その目標はありません。',
    deviceKeyRevoked: 'このブラウザの鍵は、アカウントのある組織で登録を解除されたため、もう一度登録することはできません。このブラウザで新しい鍵を作り、その鍵で登録を頼んでください。',
    teamMovedAway: 'このチームは今は別のノードで動いているため、このノードはもう、このチームへの決定を受け付けません。',
    envelopeCutShort: 'チームのノードが、この決定を反映している途中で止まりました。反映されたかどうかは分かりません。今の内容を見てから、決め直してください。',
    claimEmailIsOwner: 'そのアドレスは、ノードの管理者のアドレスです。',
    claimEmailIsGuest: 'そのアドレスは、すでにゲストとして登録されています。',
    signInAgain: 'サインインの有効期限が切れました。再読み込みして、もう一度サインインしてください。',
    deviceNotListed: 'このブラウザの鍵は、この組織でアカウントの鍵として登録されていないため、ノードはこの鍵で署名したものを受け付けません。',
    signatureDoesNotMatch: '署名がこのブラウザの鍵と一致しないため、ノードは受け付けませんでした。',
    rootKeyAtTerminal: '組織の鍵はターミナルでしか使えません。組織は、ターミナルで agency コマンドを使って変更してください。',
    promptUp: '先に、組織の鍵のマシンに出ている別の確認に答えてください。',
    promptPaused: '組織の鍵のマシンは、しばらく確認を出しません。時間をおいてやり直してください。',
  },
  writeFailure: (head: string, tail: string) => `${head}${tail}`,
  signInExpired: { title: 'サインインできていません', signIn: 'サインイン', resume: 'サインインすると、書いた内容のまま続けられます。', message: 'サインインの有効期限が切れました。再読み込みして、もう一度サインインしてください。', reload: '再読み込み', nothingToShow: 'サインインし直すまで、表示できる内容がありません。' },
  pageLoad: {
    failed: 'このページを読み込めませんでした。',
    partFailed: 'この部分を読み込めませんでした。',
    unreachable: 'ホームノードに接続できません。',
    again: 'もう一度読み込む',
    updated: '新しいバージョンが入りました。',
    reload: '再読み込み',
    reloadMayClear: '再読み込みすると、入力の途中の文字は消えることがあります。',
  },
}

export const nav: Messages['nav'] = {
  label: 'メインメニュー',
  fold: 'メニューをたたむ',
  unfold: 'メニューを開く',
  rest: (count) => `ほか ${count} 件`,
  desk: 'インボックス',
  org: 'チーム',
  organization: '組織',
  settings: '設定',
  latency: 'レイテンシ',
  /** The own menu of the person, where their name could not be read. */
  account: 'アカウント',
  tickets: 'タスク',
  talk: 'チャット',
}

export const menuCounts: Messages['menuCounts'] = {
  devicesMark: (count) => `承認待ち ${count} 件`,
  devicesUnread: '承認待ちのブラウザとアプリは、まだ読めません。',
  joinsMark: (count) => `参加の承認待ち ${count} 件`,
  joinsUnread: '参加の承認待ちは、まだ読めません。',
  requestsMark: (count) => `対応待ち ${count} 件`,
  requestsUnread: 'インボックスの件数は、まだ読めません。',
  newRepliesUnread: '新しい返信の数は、まだ読めません。',
  newRepliesJoin: '、',
}

export const settings: Messages['settings'] = {
  theme: '配色',
  themeAuto: '自動',
  themeLight: '明るい',
  themeDark: '暗い',
  language: '言語',
}

export const person: Messages['person'] = {
  states: {
    working: '作業中',
    'needs-you': 'あなたを待っています',
    waiting: '誰かを待っています',
    idle: '待機中',
    away: '席を外しています',
  },
}

export const time: Messages['time'] = {
  justNow: 'たった今',
  fromNow: (size, written, unit, isPast) =>
    unit === 'day' && size === 2 ? (isPast ? '一昨日' : '明後日') : `${written}${{ minute: '分', hour: '時間', day: '日' }[unit]}${isPast ? '前' : '後'}`,
  unknown: '時刻は分かりません',
}

export const loading: Messages['loading'] = {
  label: '読み込んでいます…',
  failed: (what, reason) => `${what}を読み込めませんでした: ${reason}`,
  retryIn: (seconds) => `${seconds} 秒後にもう一度試します。`,
  retrying: 'もう一度試しています…',
  tryAgain: 'もう一度試す',
  what: { overview: 'チームの状況', people: 'メンバーの作業状況' },
}
