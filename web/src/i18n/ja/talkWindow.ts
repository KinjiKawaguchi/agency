// チャットの窓(どのページでも残るチャット)のことば。チャットそのもののことばは talk の領域にあり、ここは窓の操作と名前だけ。
import type { Messages } from '../en'

export const talkWindow: Messages['talkWindow'] = {
  name: 'チャット',
  close: '閉じる',
  choose: 'チャットを選ぶ',
}
