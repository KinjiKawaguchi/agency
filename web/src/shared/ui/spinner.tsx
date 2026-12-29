import { cn } from "./plain-cn"

/** Something is being done. It is a picture: the words beside it say what, so it has none of its own. */
function Spinner({ className, ...props }: React.ComponentProps<"svg">) {
  return (
    <svg
      data-slot="spinner"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      aria-hidden="true"
      className={cn("size-4 animate-spin motion-reduce:animate-none", className)}
      {...props}
    >
      <path d="M12 3a9 9 0 1 0 9 9" />
    </svg>
  )
}

export { Spinner }
