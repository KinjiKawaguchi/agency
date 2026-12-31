// 音声を外へ送る前の確認。言葉はオーナーの言葉の表（docs/glossary.md）に従う。
import type { Messages } from '../en'

export const voiceConsent: Messages['voiceConsent'] = {
  title: (company) => `音声を${company}に送りますか？`,
  about: (browser, company) => `${browser}の音声認識を使います。話した音声は${company}に送られ、文字になって入力欄に入ります。`,
  cancel: 'キャンセル',
  agree: '同意してオンにする',
  who: {
    chrome: { browser: 'Chrome', company: 'Google' },
    edge: { browser: 'Edge', company: 'Microsoft' },
    safari: { browser: 'Safari', company: 'Apple' },
    other: { browser: 'ブラウザ', company: 'ブラウザの開発元' },
  },
  picture: (company) => `話した音声が${company}に送られ、文字になって入力欄に戻ってくるところ。`,
  said: '10時に集合',
  here: 'このブラウザ',
  speech: '音声',
  text: '文字',
  letter: 'あ',
}
