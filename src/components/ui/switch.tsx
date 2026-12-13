import { Switch as SwitchPrimitive } from "@base-ui/react/switch"

import { cn } from "@/lib/utils"

/**
 * 开关（base-ui Switch）：样式在 App.css 的 `.settings-switch` 里，
 * 状态通过 `data-checked` / `data-disabled` 属性驱动。
 */
function Switch({ className, ...props }: SwitchPrimitive.Root.Props) {
  return (
    <SwitchPrimitive.Root
      data-slot="switch"
      className={cn("settings-switch", className)}
      {...props}
    >
      <SwitchPrimitive.Thumb className="settings-switch-thumb" />
    </SwitchPrimitive.Root>
  )
}

export { Switch }
