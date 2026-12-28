import * as React from "react"
import { cn } from "./plain-cn"

/** One message of a conversation, at the side of whoever wrote it: `end` for one's own. */
function Message({
  className,
  align = "start",
  ...props
}: React.ComponentProps<"div"> & { align?: "start" | "end" }) {
  return (
    <div
      data-slot="message"
      data-align={align}
      className={cn("group/message flex w-full min-w-0 text-sm", className)}
      {...props}
    />
  )
}

/** The message and what stands under it, in one column. */
function MessageContent({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="message-content"
      className={cn(
        "flex w-full min-w-0 flex-col gap-1.5 wrap-anywhere group-data-[align=end]/message:items-end",
        className
      )}
      {...props}
    />
  )
}

export { Message, MessageContent }
