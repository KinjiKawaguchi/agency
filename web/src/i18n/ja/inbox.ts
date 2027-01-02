// インボックス: あなた宛てのリクエストを 1 つの一覧に並べた画面と、開いた 1 件。言葉はオーナーの言葉の表（docs/glossary.md の「リクエストと決定」）に従う。
// Apple のアプリは、このファイルと desk.ts、requestText.ts、nativeInbox.ts の言葉を照合する。
import type { Messages } from '../en'
import { nativeInbox } from './nativeInbox.ts'
import { requestText } from './requestText.ts'
import { desk } from './desk.ts'

const inboxDetails: Omit<Messages['inboxPage'], keyof typeof desk.inbox> = {
  yesterday: '昨日',
  others: 'ほかのメンバーの返信待ち',
  failedReply: '送れませんでした',
  newReply: '返信があります',
  filters: {
    places: '組織・チーム（いくつでも）',
    withCount: (word, count) => `${word}（${count}）`,
    orgAll: (org) => `${org}（すべて）`,
    froms: '起案したエージェント',
    sort: '並び順',
    sortRecent: '新しい投稿が上',
    sortNewest: '新しい順',
    sortOldest: '古い順',
    sortWaiting: '待っている人が多い順',
    withChoice: (word, choice) => `${word}：${choice}`,
    tree: 'チームと起案者',
    withOthers: 'ほかのメンバーの返信待ちも表示',
    seek: '名前、チーム',
    nothingFound: '見つかりません',
    notLoaded: 'この部分を読み込めませんでした。',
  },
  applied: {
    label: 'かけている条件',
    query: (words) => `「${words}」`,
    drop: (what) => `${what}を外す`,
    clear: 'すべて外す',
    results: (shown, all) => `条件に合うリクエスト ${shown} 件（全 ${all} 件）`,
    none: '条件に合うリクエストはありません。',
    matching: (shown) => `条件に合うリクエスト ${shown} 件`,
  },
  via: {
    agentKey: 'エージェントの鍵',
    revokedAgentKey: 'エージェントの鍵（取り消し済み）',
    agentKeyTitle: 'エージェントが自分の鍵で、ノードとは別のマシンから起案したリクエストです。',
    revokedAgentKeyTitle: 'あとから取り消されたエージェントの鍵で起案したリクエストです。まだ答えていません。',
    senderUnverified: '送った人を確認できません',
    checkBeforeDeciding: '決める前に、チームに確かめてください。',
  },
  empty: { title: 'リクエストはありません', text: 'チームから届くと、ここに表示されます。', line: '返信が必要なリクエストはありません' },
  noMatch: { title: '条件に合うリクエストはありません', line: '見つかりませんでした', text: '言葉や絞り込みを変えるか、解除してください。', clear: '条件をすべて外す' },
  failed: {
    title: 'リクエストを読み込めませんでした',
    retry: 'もう一度読み込む',
    unreachable: 'ノードに接続できません。少し待って、もう一度試してください。',
    refused: 'ノードは、リクエストの一覧を渡しませんでした。',
    other: 'ノードがいま、リクエストを返せませんでした。少し待って、もう一度試してください。',
  },
  detail: {
    gone: 'このリクエストはありません',
    goneWhy: 'ほかの場所で決めたか、送った人が取り下げたか、あなたの返信を待たなくなった可能性があります。',
    notFound: 'このリクエストは見つかりません',
    backToList: '一覧に戻る',
    back: 'インボックス',
    from: (name, when) => `${name} から · ${when}`,
    blocked: (count) => `メンバー ${count} 人が、これが決まるまで先に進めません`,
    onlyThisTeam: 'このチームのリクエストだけ見る',
    nothingOpen: '左の一覧から、1 件を開いてください。',
    missing: 'このリクエストは、インボックスにありません。決定されたか、あなたの返事を待たなくなりました。',
    missingUnread: 'このリクエストは見つかりません。読み込めなかったチームにあるのかもしれません。',
    signHere: 'まとめて署名するには、組織の鍵のノードで次を実行してください:',
    copy: 'コピー',
    copied: 'コピーしました。',
  },
  decided: {
    title: '対応済み',
    commentOnly: 'コメントだけ',
    failed: '送信できませんでした',
    unknown: '反映されたか分かりません',
    resend: '再送信',
    resendFor: (title) => `再送信: ${title}`,
    discard: '破棄',
    discardFor: (title) => `破棄: ${title}`,
    retryingAt: (when: string) => `まだ送れていません。次の再送は ${when} です。`,
    retryingNow: 'まだ送れていません。まもなく再送します。',
    refusedLead: 'ノードが決定を受け付けませんでした。',
    discardNote: '破棄すると、書いた内容つきでリクエストが一覧に戻ります。',
    discardWordsNote: '破棄すると、書いた内容が戻ります。',
    expired: '署名から 7 日を過ぎています。破棄して、もう一度決めてください。',
    unconfirmed: '送信の結果を確認できませんでした。届いている場合があります。届いていたときは、もう一度決めても、受け付けられません。',
    signInEnded: 'サインインが切れています。サインインし直すと、この決定を送ります。',
    tag: '決定済み',
    decidedAt: (when) => `決定: ${when}`,
    chosen: 'あなたの選択',
    yourNote: 'あなたの補足',
    yourComment: 'あなたのコメント',
    noRequest: 'ノードがこのリクエストを残していないため、決めた内容だけを表示しています。',
    unreadable: (reason) => `この決定を読み込めませんでした: ${reason}`,
    missing: 'この決定はもうログにありません。ノードが残すのは最新の 500 件です。',
  },
}

export const inboxPage: Messages['inboxPage'] = { ...desk.inbox, ...inboxDetails }

// ネイティブアプリには、開いたリクエストの説明を含むすべての言葉を渡す。
function nativeWords() {
  return {
    ...inboxPage,
    ...requestText,
    ...nativeInbox,
    confirm: { ...desk.inbox.confirm, ...nativeInbox.confirm },
    thread: { ...desk.inbox.thread, ...nativeInbox.thread },
    box: { ...desk.inbox.box, ...requestText.box, ...nativeInbox.box },
  }
}

export const inbox = /* @__PURE__ */ nativeWords()
