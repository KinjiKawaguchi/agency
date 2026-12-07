// The decision desk.
import type { Messages } from '../en'
import { inbox } from './inbox'
import { rootChanges } from './rootChanges'

export const desk: Messages['desk'] = {
  rootChanges,
  draftNotKept: '下書きをこのブラウザに残せていません。このタブを閉じると、書いた内容は消えます。',
  draftUnreadable: 'このブラウザに残した下書きを読めませんでした。新しく書くと、置き換わります。',
  recovery: {
    label: '組織の鍵の復旧',
    started: (org) => `${org} の組織の鍵の復旧が始まりました。`,
    startedTakingEffect: (org, time) => `${org} の組織の鍵の復旧が始まりました。${time} に有効になります。`,
    ifNotYou: '心当たりがないときは、組織の鍵のノードで取り消してください:',
    cancelByName: ['心当たりがないときは、組織の鍵のノードで、この組織を指定して ', ' を実行し、取り消してください。'],
    underway: (org) => `${org} の組織の鍵の復旧が進んでいます。`,
    underwayTakingEffect: (org, time) => `${org} の組織の鍵の復旧が進んでいます。${time} に有効になります。`,
    ownerCanCancel: '取り消せるのは、その組織の鍵のノードの管理者です。',
    newRootKey: (fingerprint) => `新しい組織の鍵: ${fingerprint}`,
    replacesRecoveryKey: 'リカバリーキーも取り替えます。',
  },
  inbox,
  pile: {
    scope: {
      only: (label) => `${label} だけを表示しています。`,
      unheld: (team) => `チーム「${team}」はありません。すべてのチームを表示しています。`,
      all: 'すべてのチームを表示',
    },
    answerFor: (label) => `${label} の代理回答`,
    showMore: (count) => `あと ${count} 件を表示`,
  },
  tray: {
    title: '送信中の決定',
    titleMessages: '送信中のメッセージ',
    titleBoth: '送信中の決定とメッセージ',
    sending: '送信中…',
    retrying: (retry: string | null) => `まだ送れていません。${retry === null ? 'まもなく再送します。' : `次の再送は ${retry} です。`}`,
    sendAgain: '再送信',
    sendAgainFor: (title: string) => `再送信: ${title}`,
    discard: '破棄',
    unreachable: '送れませんでした。ホームノードに届きません。',
    discardFor: (title: string) => `破棄: ${title}`,
    notSent: '送れませんでした',
    more: (count: number) => `ほか ${count} 件`,
    // チームのノードが優先度を断ったときの言葉(この画面の言葉で)。
    priorityRefusals: {
      harness: 'このチームは、まだ優先度を受け付けません。',
      owner: '優先度を決められるのは、チームの既定の回答者だけです。',
      newer: 'このタスクには、より新しい決定がすでに適用されています。',
    },
    // チームのノードが新しいタスクを断ったときの言葉。
    ticketRefusals: {
      harness: 'このチームのボードは、ここからはタスクを受け付けません。',
      owner: 'このタスクを作れるのは、このチームの既定の回答者だけです。',
    },
  },
  recent: {
    chose: (choice) => `「${choice}」を選びました。`,
    answeredFor: (label) => `${label} の代理回答をしました。`,
    underMinute: '1 分以内',
    // Read by the Android and Apple apps, whose desk words come from this catalog; the web screen says a refusal with the shared write-failure words instead.
    refusedDetail: (reason) => `チームのノードが受け付けませんでした: ${reason}`,
    // タスクの優先度を決める決定: 依頼への回答ではないので、記録には決めた内容を書く。
    priorityNames: { highest: '最優先', high: '高', medium: '中', low: '低', deferred: '後回し' },
    prioritySet: (ticket, priority) => `${ticket} の優先度を「${priority}」にしました。`,
    priorityCleared: (ticket) => `${ticket} の優先度を外しました。`,
    // タスクを作る決定: 依頼への回答ではないので、記録には頼んだ内容を書く。
    newTicket: '新しいタスク。',
    newTicketWith: (priority) => `新しいタスク、優先度「${priority}」。`,
    unavailable: (reason) => `最近の決定を読み込めませんでした: ${reason}`,
  },
  paper: {
    noteLabelOpen: '答え',
    needAnswer: '選択肢を選ぶか、答えを書いてください。',
    needDecision: '判断を書いてください。',
    sendFailed: '送れませんでした。',
    refused: (reason) => `チームのノードが決定を受け付けませんでした: ${reason}`,
    cannotSign: {
      prompt: '決めたりコメントしたりするには、このブラウザを追加してください。書いた内容は残してあります。',
      promptIn: (org) => `このブラウザは、${org} に追加されていないか、${org} から外されています。${org} に追加すると、決めたりコメントしたりできます。書いた内容は残してあります。`,
      asked: (org) => `このブラウザの ${org} への追加は、承認を待っています。${org} に入っている、署名に使う別のブラウザかアプリで承認すると、決めたりコメントしたりできます。書いた内容は残してあります。`,
      askedHow: '承認のしかた',
      add: 'このブラウザを追加',
      unsupported: 'このブラウザでは、決定に署名する鍵を作れません。最新の Chrome、Safari、Firefox で、HTTPS で開いてください。書いた内容は残してあります。',
    },
  },
}
