// チャットの窓(どのページでも残るチャット)のことば。チャットそのもののことばは talk の領域にあり、ここは窓の操作と名前だけ。
import type { Messages } from '../en'

export const talkWindow: Messages['talkWindow'] = {
  name: 'チャット',
  close: '閉じる',
  back: 'チャットへ戻る',
  dock: '横に固定する',
  float: '窓にする',
  minimize: '最小化',
  choose: 'チャットを選ぶ',
}
