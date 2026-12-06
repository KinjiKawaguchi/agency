// The frame of every screen: the app’s own messages, the menu, the settings, the person, the time, and what shows while a page loads.
import type { Messages } from '../en'

export const app: Messages['app'] = {
  name: 'Agency',
  loading: '読み込み中…',
  replica: {
    staleCopy: (when, reason) => `このチームは ${when} に読んだ写しを表示しています。チームのノードに接続できません: ${reason}`,
    neverRead: (reason) => `このチームのノードはまだ読めていません: ${reason}`,
    staleCopyFor: (when, cause) => `このチームは ${when} に読んだ写しを表示しています。${cause}`,
    neverReadFor: (cause) => `このチームは、まだ読めていません。${cause}`,
  },
  reasonCodes: {
    couldNotReach: 'このノードは、チームのノードから答えを得られませんでした。',
    refused: 'チームのノードがエラーを返しました。',
    notServed: 'チームのノードは、求めたものを提供していません。',
    badAnswer: 'チームのノードが返した答えは、使えませんでした。',
    notAsked: 'このノードは、まだチームのノードに問い合わせていません。',
    unknown: '理由は分かりません。',
  },
  notice: {
    copy: (when: string) => `${when} に読んだ写し`,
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
  writeFailure: (head: string, tail: string) => `${head}${tail}`,
  signInExpired: { message: 'サインインの有効期限が切れました。再読み込みして、もう一度サインインしてください。', reload: '再読み込み', nothingToShow: 'サインインし直すまで、表示できる内容がありません。' },
  pageLoad: {
    failed: 'このページを読み込めませんでした。',
    tryAgain: 'もう一度試す',
    newVersion: 'このページを読み込めませんでした。新しい版の Agency が入った可能性があり、このタブが持っている画面は古くなっています。',
    reload: '再読み込み',
  },
}

export const nav: Messages['nav'] = {
  label: 'メインメニュー',
  desk: 'インボックス',
  org: '単位',
  organization: '組織',
  settings: '設定',
  tickets: 'タスク',
  talk: '会話',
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
