import { useEffect, useState } from "react";
import { CopyIcon, Loader2Icon } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { SelectField } from "@/components/ui/select-field";
import { CodeEditor } from "@/components/editor/code-editor";
import { httpCodegen } from "@/lib/api";
import { toHttpConfig } from "@/lib/request-config";
import type { RequestTab } from "@/stores/tabs-store";

const LANGUAGES = [
  { value: "curl", label: "cURL" },
  { value: "javascript", label: "JavaScript" },
  { value: "python", label: "Python" },
  { value: "go", label: "Go" },
  { value: "java", label: "Java" },
];

/** 把当前 HTTP 请求生成成 cURL / JavaScript / Python / Go / Java 代码。 */
export function CodegenDialog({
  open,
  onOpenChange,
  tab,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  tab: RequestTab;
}) {
  const [language, setLanguage] = useState("curl");
  const [code, setCode] = useState("");
  const [pending, setPending] = useState(false);

  useEffect(() => {
    if (!open) return;
    setPending(true);
    httpCodegen({ config: toHttpConfig(tab.document), language })
      .then(setCode)
      .catch((error) => {
        setCode("");
        toast.error(error instanceof Error ? error.message : String(error));
      })
      .finally(() => setPending(false));
  }, [open, language, tab.document]);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      toast.success("已复制到剪贴板");
    } catch {
      toast.error("复制失败，请手动选择代码");
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-3xl">
        <DialogHeader>
          <DialogTitle>生成代码</DialogTitle>
          <DialogDescription>
            变量占位符会原样保留；{"{{variable}}"} 形式的片段仍由发送时的环境决定。
          </DialogDescription>
        </DialogHeader>
        <div className="flex items-center gap-2">
          <SelectField
            className="w-40"
            value={language}
            onValueChange={setLanguage}
            options={LANGUAGES}
          />
          <Button variant="outline" size="sm" onClick={() => void copy()} disabled={!code}>
            <CopyIcon /> 复制
          </Button>
          {pending ? <Loader2Icon className="size-4 animate-spin text-muted-foreground" /> : null}
        </div>
        <CodeEditor
          value={code}
          language={codeLanguage(language)}
          readOnly
          minHeight={320}
        />
        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            关闭
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function codeLanguage(language: string) {
  switch (language) {
    case "javascript":
      return "javascript";
    case "python":
      return "python";
    case "go":
      return "go";
    case "java":
      return "java";
    default:
      return "shell";
  }
}
