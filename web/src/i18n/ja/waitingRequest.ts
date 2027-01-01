// だれの返信を待っているか。リクエストの名前を示す行と、開いたリクエストの見出しの言葉。
import type { Messages } from '../en'

export const waitingRequest: Messages['waitingRequest'] = {
  mine: '返信待ち',
  another: 'ほかのメンバーの返信待ちです',
}
