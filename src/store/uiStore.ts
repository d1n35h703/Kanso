import { create } from "zustand";

export type ThemeMode = "light" | "dark";

const THEME_STORAGE_KEY = "hub_theme";
const AUTO_SYNC_STORAGE_KEY = "hub_auto_sync";

function loadInitialAutoSync(): boolean {
  try {
    const saved = localStorage.getItem(AUTO_SYNC_STORAGE_KEY);
    if (saved === "false") return false;
  } catch {
    // Ignore storage errors
  }
  return true;
}

function loadInitialTheme(): ThemeMode {
  try {
    const saved = localStorage.getItem(THEME_STORAGE_KEY);
    if (saved === "dark" || saved === "light") {
      applyThemeToDom(saved);
      return saved;
    }
  } catch {
    // Ignore storage errors in restricted environments
  }
  applyThemeToDom("light");
  return "light";
}

function applyThemeToDom(theme: ThemeMode) {
  if (typeof document !== "undefined") {
    document.documentElement.dataset.theme = theme;
  }
}

interface UiState {
  sidebarCollapsed: boolean;
  commandPaletteOpen: boolean;
  theme: ThemeMode;
  autoSyncEnabled: boolean;
  isAutoSyncing: boolean;
  toggleSidebar: () => void;
  setCommandPaletteOpen: (open: boolean) => void;
  setTheme: (theme: ThemeMode) => void;
  toggleTheme: () => void;
  setAutoSyncEnabled: (enabled: boolean) => void;
  setSyncState: (syncing: boolean) => void;
}

export const useUiStore = create<UiState>((set) => ({
  sidebarCollapsed: false,
  commandPaletteOpen: false,
  theme: loadInitialTheme(),
  autoSyncEnabled: loadInitialAutoSync(),
  isAutoSyncing: false,
  toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
  setCommandPaletteOpen: (open: boolean) => set({ commandPaletteOpen: open }),
  setTheme: (theme: ThemeMode) => {
    applyThemeToDom(theme);
    try {
      localStorage.setItem(THEME_STORAGE_KEY, theme);
    } catch {
      // Ignore storage errors
    }
    set({ theme });
  },
  toggleTheme: () =>
    set((state) => {
      const next: ThemeMode = state.theme === "dark" ? "light" : "dark";
      applyThemeToDom(next);
      try {
        localStorage.setItem(THEME_STORAGE_KEY, next);
      } catch {
        // Ignore storage errors
      }
      return { theme: next };
    }),
  setAutoSyncEnabled: (enabled: boolean) => {
    try {
      localStorage.setItem(AUTO_SYNC_STORAGE_KEY, enabled ? "true" : "false");
    } catch {
      // Ignore storage errors
    }
    set({ autoSyncEnabled: enabled });
  },
  setSyncState: (syncing: boolean) => set({ isAutoSyncing: syncing }),
}));
