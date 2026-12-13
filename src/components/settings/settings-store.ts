import { create } from "zustand";

/** 设置页的分区 id（同时用于主窗口深链跳转到某个分区）。 */
export type SettingsSectionId =
  | "appearance"
  | "general"
  | "workspace"
  | "capture"
  | "certificates"
  | "data"
  | "about";

interface SettingsState {
  /** 当前显示的分区。 */
  active: SettingsSectionId;
  /** 搜索框内容；非空时展示所有命中的分区。 */
  query: string;
  /** 各分区是否有未保存的修改（导航上显示小圆点）。 */
  dirty: Partial<Record<SettingsSectionId, boolean>>;
  setActive: (id: SettingsSectionId) => void;
  setQuery: (query: string) => void;
  setDirty: (id: SettingsSectionId, dirty: boolean) => void;
}

export const useSettingsStore = create<SettingsState>((set) => ({
  active: "appearance",
  query: "",
  dirty: {},
  setActive: (active) => set({ active }),
  setQuery: (query) => set({ query }),
  setDirty: (id, dirty) =>
    set((state) => {
      if (!!state.dirty[id] === dirty) return state;
      const next = { ...state.dirty };
      if (dirty) {
        next[id] = true;
      } else {
        delete next[id];
      }
      return { dirty: next };
    }),
}));
