import { PlusIcon, Trash2Icon } from "lucide-react";
import { cn } from "@/lib/utils";
import type { KeyValue } from "@/lib/api";
import { VariableInput } from "./variable-input";

type KeyValueEditorProps = {
  items: KeyValue[];
  onChange: (items: KeyValue[]) => void;
  keyPlaceholder?: string;
  valuePlaceholder?: string;
  addLabel?: string;
  /** 值以掩码显示（机密变量）。 */
  maskValues?: boolean;
  /** 表头文字，默认「Key / Value」。 */
  keyLabel?: string;
  valueLabel?: string;
};

const GRID = "grid grid-cols-[2rem_minmax(0,0.85fr)_minmax(0,1.15fr)_2rem] items-center";

/**
 * Query Params / Headers / 表单字段的通用键值编辑器。
 *
 * 表格化呈现：行内输入框没有自己的边框，靠行分隔线划分单元格，
 * 聚焦时才点亮当前单元格——比「每格一个带框输入框」安静得多。
 */
export function KeyValueEditor({
  items,
  onChange,
  keyPlaceholder = "key",
  valuePlaceholder = "value",
  addLabel = "添加一行",
  maskValues = false,
  keyLabel = "Key",
  valueLabel = "Value",
}: KeyValueEditorProps) {
  const update = (index: number, patch: Partial<KeyValue>) => {
    onChange(items.map((item, position) => (position === index ? { ...item, ...patch } : item)));
  };

  const remove = (index: number) => {
    onChange(items.filter((_, position) => position !== index));
  };

  const add = () => {
    onChange([...items, { key: "", value: "", enabled: true }]);
  };

  return (
    <div className="kv-table">
      <div
        className={cn(
          GRID,
          "kv-head",
        )}
      >
        <span />
        <span className="px-2.5 py-1.5">{keyLabel}</span>
        <span className="px-2.5 py-1.5">{valueLabel}</span>
        <span />
      </div>

      {items.length === 0 ? (
        <p className="px-2.5 py-3 text-xs text-muted-foreground">暂无条目</p>
      ) : (
        <div>
          {items.map((item, index) => (
            <div key={index} className={cn(GRID, "kv-row group")}>
              <label className="flex items-center justify-center">
                <input
                  type="checkbox"
                  className="size-3.5 cursor-pointer accent-primary"
                  checked={item.enabled}
                  title={item.enabled ? "已启用" : "已禁用"}
                  onChange={(event) => update(index, { enabled: event.target.checked })}
                />
              </label>

              <div className={cn("kv-cell min-w-0", !item.enabled && "opacity-55")}>
                <VariableInput
                  className="min-w-0"
                  inputClassName="font-mono text-xs"
                  value={item.key}
                  placeholder={keyPlaceholder}
                  onValueChange={(key) => update(index, { key })}
                />
              </div>

              <div className={cn("kv-cell min-w-0", !item.enabled && "opacity-55")}>
                <VariableInput
                  className="min-w-0"
                  inputClassName="font-mono text-xs"
                  type={maskValues ? "password" : "text"}
                  value={item.value}
                  placeholder={valuePlaceholder}
                  onValueChange={(value) => update(index, { value })}
                />
              </div>

              <button
                type="button"
                title="删除该行"
                onClick={() => remove(index)}
                className="flex size-6 items-center justify-center rounded-md text-muted-foreground opacity-0 transition-opacity group-hover:opacity-100 hover:bg-muted hover:text-destructive focus-visible:opacity-100"
              >
                <Trash2Icon className="size-3.5" />
              </button>
            </div>
          ))}
        </div>
      )}

      <button
        type="button"
        onClick={add}
        className="kv-add flex w-full items-center gap-1.5 px-2.5 py-1.5 text-left text-xs transition-colors"
      >
        <PlusIcon className="size-3.5" />
        {addLabel}
      </button>
    </div>
  );
}
