// 設定の画面: 4 つの区切りの 1 行ずつの一覧と、開いた 1 行。言葉はオーナーの言葉の表（docs/glossary.md）に従う。
import type { Messages } from '../en'

export const settingsScreen: Messages['settingsScreen'] = {
  title: '設定',
  loading: '読み込み中です。',
  groups: { security: 'セキュリティ', connections: 'つながり', notices: '通知', look: '表示' },
  rows: {
    browsers: '署名に使うブラウザとアプリ',
    confirm: '決める前の確認',
    node: 'ホームノード',
    speed: 'ノードの応答速度',
    notices: '通知とウィジェット',
    look: '配色と言語',
  },
  about: {
    browsers: 'この名前のブラウザとアプリが、あなたの決定に署名できます。',
    confirm: '決定に署名する前に、確認の画面を出すかどうかです。',
    node: 'あなた専用の窓口です。チームとのやりとりは、すべてここを通ります。',
    speed: 'ノードが測った速さと、各クライアントが報告した速さです。',
    notices: 'あなたを待っているリクエストを、知らせる方法です。',
    look: 'このブラウザでの、アプリの見え方です。',
  },
  values: {
    count: (count) => `${count} つ`,
    connected: 'つながっています',
    on: 'オン',
    off: 'オフ',
    unreadable: '読み込めません',
    notMeasured: '測定がありません',
  },
  node: { address: 'アドレス', version: 'バージョン', state: '状態' },
  back: '設定',
  failed: { text: '読み込めませんでした: ホームノードに届きません。', retry: 'もう一度読み込む' },
  look: { theme: '配色', language: '言語' },
}
