import type { talkNative as english } from '../en/talkNative'

// What the chats of the iPhone, Android and desktop apps say and the chats of the web do not. Their tools and tests read this file beside talk.ts; no screen of the web loads it.
export const talkNative: typeof english = {
  awaitingReply: '返信待ち',
  head: {
    searchFailed: (reason) => `検索できませんでした: ${reason}`,
    searchBefore: '下は検索前の一覧です。',
    searchAgain: 'もう一度読み込む',
    teams: 'チーム',
    noMatch: 'あてはまるエージェントはいません。',
    query: (words: string) => `「${words}」`,
    removeQuery: (words: string) => `検索「${words}」を外す`,
    removeTeam: (label: string) => `チームの絞り込み「${label}」を外す`,
  },
  last: (kind: 'message' | 'reply' | 'held' | 'unknown', when: string) => (kind === 'message' ? `${when}に送信` : kind === 'unknown' ? when : `${when}に返信`),
  noConversation: 'まだ何も書かれていません',
  nothingWritten: 'まだ何も書かれていません。',
  waitingFor: (label: string) => `${label}の返信を待っています`,
  held: 'この返信は止めました。秘密のような文字列が入っていたためです。中身は出しません。',
  notFound: 'このエージェントとのチャットはありません。チームがもう受け付けていない可能性があります。',
  readFailed: 'チャットを今は読み取れませんでした。表示しているのは最後に読み取れた内容です。',
}
