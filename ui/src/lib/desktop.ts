import { getCurrentWindow } from "@tauri-apps/api/window"

export const isDesktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window
export const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent)

export function appWindow() {
  return getCurrentWindow()
}
