// 会話の窓(どのページでも残る会話)のことば。会話そのもののことばは talk の領域にあり、ここは窓の操作と名前だけ。
import type { Messages } from '../en'

export const talkWindow: Messages['talkWindow'] = {
  name: '会話',
  dock: '横に固定',
  float: '浮かせる',
  minimize: '小さくする',
  close: '閉じる',
  choose: '会話を選ぶ',
}
