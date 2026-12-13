import { RouterProvider } from "@tanstack/react-router";
import { AppProviders } from "@/layout/providers/app-providers";
import { router } from "@/app/router";
import { SettingsWindowPage } from "@/pages/settings-window-page";

function App() {
  // 独立设置窗口由 tauri.conf.json 以 ?window=settings 打开，走自己的外壳，
  // 不进入主窗口的路由 / 工作区布局。
  const isSettingsWindow =
    typeof window !== "undefined" &&
    new URLSearchParams(window.location.search).get("window") === "settings";

  return (
    <AppProviders>
      {isSettingsWindow ? <SettingsWindowPage /> : <RouterProvider router={router} />}
    </AppProviders>
  );
}

export default App;
