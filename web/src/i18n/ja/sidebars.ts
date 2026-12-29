// サイドバーそのものの操作のことば: 隠すボタン、また表示するボタン、幅を変える端。各サイドバーの名前をその中で言う。
import type { Messages } from '../en'

export const sidebars: Messages['sidebars'] = {
  hide: (name: string) => `${name}を隠す`,
  show: (name: string) => `${name}を表示`,
  width: (name: string) => `${name}の幅`,
  keys: 'ドラッグか矢印キーで幅を変えます。Enter で隠します。',
  names: {
    inbox: '一覧',
    units: 'チームの木',
    drawer: 'スレッドとコメント',
    talk: 'チャット',
  },
}
