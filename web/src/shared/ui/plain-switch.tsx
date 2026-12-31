import * as React from "react"

/**
 * The switch (switch.tsx) for a page that must stay light: the same look, with neither Base UI nor the cn package. It stands as `isOn` says and never turns by itself. While it is busy it
 * takes no press, and keeps the focus.
 */
function PlainSwitch({
  isOn,
  isBusy = false,
  onPress,
  ...props
}: Pick<React.ComponentProps<"button">, "id" | "aria-label" | "aria-labelledby"> & {
  isOn: boolean
  isBusy?: boolean
  onPress: () => void
}) {
  const state = isOn ? { "data-checked": "" } : { "data-unchecked": "" }
  return (
    <button
      type="button"
      role="switch"
      data-slot="switch"
      data-size="default"
      aria-checked={isOn}
      aria-busy={isBusy}
      aria-readonly={isBusy || undefined}
      onClick={isBusy ? undefined : onPress}
      className="p-0 peer group/switch relative inline-flex shrink-0 items-center rounded-full border border-transparent transition-colors duration-(--time-change) after:absolute after:-inset-x-3 after:-inset-y-3 aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20 data-[size=default]:h-6 data-[size=default]:w-10 data-[size=sm]:h-5 data-[size=sm]:w-8 dark:aria-invalid:border-destructive/50 dark:aria-invalid:ring-destructive/40 data-checked:bg-primary data-unchecked:bg-(--idle) data-disabled:cursor-not-allowed data-disabled:opacity-50"
      {...state}
      {...props}
    >
      <span
        data-slot="switch-thumb"
        className="pointer-events-none block ml-px rounded-full bg-background ring-0 transition-transform duration-(--time-change) ease-(--ease-move) motion-reduce:transition-none group-data-[size=default]/switch:size-5 group-data-[size=sm]/switch:size-4 group-data-[size=default]/switch:data-checked:translate-x-4 group-data-[size=sm]/switch:data-checked:translate-x-3 dark:data-checked:bg-primary-foreground group-data-[size=default]/switch:data-unchecked:translate-x-0 group-data-[size=sm]/switch:data-unchecked:translate-x-0 dark:data-unchecked:bg-foreground"
        {...state}
      />
    </button>
  )
}

export { PlainSwitch }
