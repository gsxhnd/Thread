import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { ThemeProvider as NextThemesProvider, useTheme } from "next-themes";
import { useEffect, type ReactNode } from "react";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Toaster } from "@/components/ui/sonner";
import { getPlatform, isTauri } from "@/lib/platform";
import { ensureVariableCompletion } from "@/lib/editor/monaco";
import { collectVariableSuggestions } from "@/lib/variables";
import { onThemeChanged, readStoredTheme } from "@/lib/theme";
import { useAppStore } from "@/stores/app-store";
import { useUiStore } from "@/stores/ui-store";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 5_000,
      retry: 1,
      refetchOnWindowFocus: false,
    },
  },
});

function applyWindowChrome() {
  const platform = getPlatform();
  const tauri = isTauri();
  const root = document.documentElement;
  root.dataset.platform = platform;
  // 区分桌面壳与浏览器预览：只有 Tauri 窗口才需要给系统标题栏按钮让位。
  root.dataset.desktop = tauri ? "tauri" : "web";
  if (tauri && platform === "macos") {
    root.dataset.windowChrome = "macos-tauri";
  } else {
    delete root.dataset.windowChrome;
  }
}

type AppProvidersProps = {
  children: ReactNode;
};

/**
 * 主题同步：启动时读取 `config.toml` 的 appearance 分区，并监听其他窗口的变更。
 *
 * 设置页是独立窗口，next-themes 的 localStorage 不保证跨窗口实时同步，
 * 所以主题以配置文件为准，变更通过事件广播。
 */
function ThemeSync() {
  const { setTheme } = useTheme();

  useEffect(() => {
    void readStoredTheme().then((stored) => {
      if (stored) setTheme(stored);
    });
    return onThemeChanged((theme) => setTheme(theme));
  }, [setTheme]);

  return null;
}

export function AppProviders({ children }: AppProvidersProps) {
  useEffect(() => {
    applyWindowChrome();
    void useUiStore.getState().hydrate();
    // Rust 侧启动时会尝试恢复上次的工作区，这里把状态同步到前端。
    void useAppStore.getState().bootstrap();
    // Monaco Body 编辑器中的 {{变量}} 补全。
    ensureVariableCompletion(() => collectVariableSuggestions(useAppStore.getState().snapshot));
  }, []);

  return (
    <QueryClientProvider client={queryClient}>
      <NextThemesProvider
        attribute="class"
        defaultTheme="system"
        enableSystem
        disableTransitionOnChange
      >
        <ThemeSync />
        <TooltipProvider delay={300}>
          {children}
          <Toaster position="bottom-right" />
        </TooltipProvider>
      </NextThemesProvider>
    </QueryClientProvider>
  );
}

export { queryClient };
