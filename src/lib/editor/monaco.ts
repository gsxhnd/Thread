/**
 * Monaco Editor 本地化装配。
 *
 * 使用 npm 包内的 ESM 入口（不走 CDN），满足桌面离线运行与 CSP
 * （`worker-src 'self' blob:`）。编辑器用于请求 Body 编辑与响应只读展示。
 */
import * as monaco from "monaco-editor";
import { findVariableQuery } from "@/lib/variables";
import editorWorker from "monaco-editor/editor/editor.worker?worker";
import jsonWorker from "monaco-editor/language/json/json.worker?worker";

type MonacoEnvironmentLike = {
  getWorker: (workerId: string, label: string) => Worker;
};

const environment: MonacoEnvironmentLike = {
  getWorker(_workerId, label) {
    if (label === "json") {
      return new jsonWorker();
    }
    return new editorWorker();
  },
};

(self as unknown as { MonacoEnvironment: MonacoEnvironmentLike }).MonacoEnvironment =
  environment;

export { monaco };

export const MONACO_THEME_LIGHT = "thread-light";
export const MONACO_THEME_DARK = "thread-dark";

let themesDefined = false;

/** 定义与应用主题一致的编辑器主题（只注册一次）。 */
export function ensureMonacoThemes() {
  if (themesDefined) return;
  themesDefined = true;
  monaco.editor.defineTheme(MONACO_THEME_LIGHT, {
    base: "vs",
    inherit: true,
    rules: [
      { token: "comment", foreground: "8A93A8", fontStyle: "italic" },
      { token: "keyword", foreground: "6D4AFF" },
      { token: "string", foreground: "0E8FA8" },
      { token: "number", foreground: "B4477A" },
      { token: "type", foreground: "2D6CB5" },
      { token: "delimiter", foreground: "7A8499" },
    ],
    colors: {
      "editor.background": "#00000000",
      "editorGutter.background": "#00000000",
      "editor.foreground": "#283043",
      "editorLineNumber.foreground": "#A6AEBC",
      "editorLineNumber.activeForeground": "#6D4AFF",
      "editorCursor.foreground": "#6D4AFF",
      "editor.selectionBackground": "#E5E0FF",
      "editor.inactiveSelectionBackground": "#EEEBFF",
      "editorIndentGuide.background1": "#E8EAF0",
      "editorWidget.background": "#FFFFFF",
      "editorWidget.border": "#E1E4EC",
      "editorSuggestWidget.background": "#FFFFFF",
      "editorSuggestWidget.border": "#E1E4EC",
      "editorSuggestWidget.selectedBackground": "#F0EEFF",
    },
  });
  monaco.editor.defineTheme(MONACO_THEME_DARK, {
    base: "vs-dark",
    inherit: true,
    rules: [
      { token: "comment", foreground: "6F7A91", fontStyle: "italic" },
      { token: "keyword", foreground: "C4B5FD" },
      { token: "string", foreground: "7DD3FC" },
      { token: "number", foreground: "F0ABFC" },
      { token: "type", foreground: "93C5FD" },
      { token: "delimiter", foreground: "7C879E" },
    ],
    colors: {
      "editor.background": "#00000000",
      "editorGutter.background": "#00000000",
      "editor.foreground": "#E7EAF3",
      "editorLineNumber.foreground": "#535E75",
      "editorLineNumber.activeForeground": "#B9A5FF",
      "editorCursor.foreground": "#B9A5FF",
      "editor.selectionBackground": "#403A73",
      "editor.inactiveSelectionBackground": "#302C55",
      "editorIndentGuide.background1": "#262C3A",
      "editorWidget.background": "#1C2130",
      "editorWidget.border": "#2E3546",
      "editorSuggestWidget.background": "#1C2130",
      "editorSuggestWidget.border": "#2E3546",
      "editorSuggestWidget.selectedBackground": "#2E2A52",
    },
  });
  monaco.languages.register({ id: "graphql" });
  monaco.languages.setMonarchTokensProvider("graphql", {
    tokenizer: {
      root: [
        [/#.*$/, "comment"],
        [/"([^"\\]|\\.)*"/, "string"],
        [/\b(query|mutation|subscription|fragment|on|true|false|null)\b/, "keyword"],
        [/\$[A-Za-z_]\w*/, "variable"],
        [/[{}()[\]:!@]/, "delimiter"],
        [/\d+/, "number"],
        [/[A-Za-z_]\w*/, "identifier"],
      ],
    },
  });
}

export function currentMonacoTheme(): string {
  const isDark =
    typeof document !== "undefined" &&
    document.documentElement.classList.contains("dark");
  return isDark ? MONACO_THEME_DARK : MONACO_THEME_LIGHT;
}

/** 从 Content-Type 推断 Monaco 语言 id。 */
export function languageFromContentType(contentType?: string | null): string {
  if (!contentType) return "plaintext";
  const value = contentType.toLowerCase();
  if (value.includes("json")) return "json";
  if (value.includes("html")) return "html";
  if (value.includes("xml")) return "xml";
  if (value.includes("javascript")) return "javascript";
  if (value.includes("typescript")) return "typescript";
  if (value.includes("css")) return "css";
  if (value.includes("markdown")) return "markdown";
  if (value.includes("yaml")) return "yaml";
  if (value.includes("graphql")) return "graphql";
  if (value.includes("x-www-form-urlencoded")) return "plaintext";
  return "plaintext";
}

/** 猜测一段文本的语言（用于 JSON / XML / HTML 自动高亮）。 */
export function detectLanguage(text: string): string {
  const trimmed = text.trim();
  if (!trimmed) return "plaintext";
  if (trimmed.startsWith("{") || trimmed.startsWith("[")) {
    try {
      JSON.parse(trimmed);
      return "json";
    } catch {
      return "plaintext";
    }
  }
  if (trimmed.startsWith("<!DOCTYPE") || trimmed.startsWith("<html")) return "html";
  if (trimmed.startsWith("<")) return "xml";
  return "plaintext";
}

export interface CompletionVariable {
  key: string;
  source: string;
  secret?: boolean;
}

let variableCompletionRegistered = false;

/**
 * 在 Monaco 中注册 `{{变量}}` 补全（Body 编辑器用）。
 *
 * 通过 getter 惰性读取当前工作区变量，因此工作区/环境变化后无需重新注册。
 */
export function ensureVariableCompletion(
  getVariables: () => CompletionVariable[],
) {
  if (variableCompletionRegistered) return;
  variableCompletionRegistered = true;

  monaco.languages.registerCompletionItemProvider(
    ["json", "plaintext", "xml", "html", "javascript", "yaml"],
    {
      triggerCharacters: ["{"],
      provideCompletionItems(model, position) {
        const before = model.getValueInRange({
          startLineNumber: 1,
          startColumn: 1,
          endLineNumber: position.lineNumber,
          endColumn: position.column,
        });
        const query = findVariableQuery(before, before.length);
        if (!query) return { suggestions: [] };

        // 替换范围覆盖已输入的 `{{prefix`，插入完整的 `{{key}}`。
        const startColumn = Math.max(1, position.column - (query.query.length + 2));
        const range = new monaco.Range(
          position.lineNumber,
          startColumn,
          position.lineNumber,
          position.column,
        );

        return {
          suggestions: getVariables().map((variable) => ({
            label: variable.key,
            kind: monaco.languages.CompletionItemKind.Variable,
            detail: variable.secret ? `${variable.source}（机密）` : variable.source,
            documentation: `插入 {{${variable.key}}}`,
            insertText: `{{${variable.key}}}`,
            filterText: variable.key,
            range,
          })),
        };
      },
    },
  );
}
