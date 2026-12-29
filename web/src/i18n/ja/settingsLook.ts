// 設定の「表示と入力」のページ。言葉はオーナーの言葉の表（docs/glossary.md）に従う。
import type { Messages } from '../en'

export const settingsLook: Messages['settingsLook'] = {
  title: '表示と入力',
  display: '表示',
  input: '入力',
  inbox: 'インボックス',
  theme: 'カラー',
  themes: { auto: 'デバイスに同期', light: 'ライト', dark: 'ダーク' },
  consent: { title: '音声をブラウザの提供元に送る', about: '文字にするために使われます。' },
  confirm: {
    label: '送信前に確認する',
    about: '送信前の確認とは',
    on: 'オン',
    off: 'オフ',
    picture: 'オンのときは、「決める」を押すと確認の画面が出て、そこで送ります。オフのときは、「決める」を押すとすぐに署名して送ります。',
    except: '書き直された説明を読んだあとは、オフでも確認します。',
    sent: '送信しました',
    request: '新しい画面の色を決める',
    sender: 'bob から',
    first: '青',
    second: '緑',
  },
}
