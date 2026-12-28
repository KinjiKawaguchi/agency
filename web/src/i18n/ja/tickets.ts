// タスクの優先度の語。ウェブが画面に出すのは set.notSent だけで、ほかの語は、このファイルと同じ語を使う iPhone アプリのためにある。
import type { Messages } from '../en'

export const tickets: Messages['tickets'] = {
  priorities: { highest: '最優先', high: '高', medium: '中', low: '低', deferred: '後回し', unknown: 'この画面が知らない優先度', none: '優先度なし' },
  // タスクの優先度を決める: チームの既定の回答者の決定。このブラウザが署名し、ほかの決定と同じように送る。
  set: {
    placeholder: '優先度を決める…',
    notSent: '優先度を送れませんでした。',
  },
}
