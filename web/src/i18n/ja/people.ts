// Why a piece of work is blocked, wherever blocked work is said.
import type { Messages } from '../en'

export const people: Messages['people'] = {
  blockedReasons: {
    needsDecision: '返信待ち',
    external: '外部の対応待ち',
    waitingOnPrevious: '先行する仕事待ち',
    timeOrEquipment: '時間か機材待ち',
  },
}
