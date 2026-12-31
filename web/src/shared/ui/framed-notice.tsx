import { FramedNoticeContent, type FramedNoticeProps } from './framed-notice-content'
import './framed-notice.css'

/** The reason and the available actions stay with the heading of a notice. */
export function FramedNotice(props: FramedNoticeProps) {
  return <FramedNoticeContent {...props} isFramed />
}
