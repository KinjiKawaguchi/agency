// 設定の画面: 5 つの区切りの 1 行ずつの一覧と、開いた 1 行。言葉はオーナーの言葉の表（docs/glossary.md）に従う。
import type { Messages } from '../en'

export const settingsScreen: Messages['settingsScreen'] = {
  title: '設定',
  loading: '読み込み中です。',
  groups: { security: 'セキュリティ', connections: 'つながり', org: '組織', notices: '通知', look: '表示' },
  rows: {
    members: '組織のメンバー',
    history: '組織の変更履歴',
    browsers: '署名に使うブラウザとアプリ',
    confirm: '決める前の確認',
    node: 'ホームノード',
    speed: 'ノードの応答速度',
    notices: '通知とウィジェット',
    look: '配色と言語',
  },
  about: {
    members: '各組織にだれがいるか、そのブラウザとアプリ、まだ参加していない人、組織の鍵の署名を待つ変更を見ます。読むだけです。人の変更は、組織の鍵を持つ機械で agency から、ルートの署名つきの版として行います。',
    history: 'ノードが保管している組織の版を、古い順に見ます。ルートがいつ署名したか、署名が何を示したか、何を変えたかです。読むだけで、署名の判定は、この画面ではなくノードが行います。',
    browsers: 'この名前のブラウザとアプリが、あなたの決定に署名できます。',
    confirm: '決定に署名する前に、確認の画面を出すかどうかです。',
    node: 'あなた専用の窓口です。チームとのやりとりは、すべてここを通ります。',
    speed: 'ノードが測った速さと、この画面が測った速さです。',
    notices: 'あなたを待っているリクエストを、知らせる方法です。',
    look: 'このブラウザでの、アプリの見え方です。',
  },
  values: {
    count: (count) => `${count} つ`,
    people: (count) => `人 ${count}`,
    connected: 'つながっています',
    on: 'オン',
    off: 'オフ',
    unreadable: '読み込めません',
    notMeasured: '測定がありません',
  },
  node: { address: 'アドレス', version: 'バージョン', state: '状態' },
  back: '設定',
  failed: { title: '読み込めませんでした。', retry: 'もう一度読み込む' },
}
