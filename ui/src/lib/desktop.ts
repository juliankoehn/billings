import { getCurrentWindow } from "@tauri-apps/api/window"

export const isDesktop = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window
export const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent)

export const isLinux = typeof navigator !== "undefined" && /Linux/i.test(navigator.userAgent) && !/Android/i.test(navigator.userAgent)

// Unter Linux zeichnet die App ihren Fensterrahmen selbst: runde Ecken, außer maximiert oder im Vollbild.
export async function initWindowFrame() {
  if (!isDesktop || !isLinux) return
  const root = document.documentElement
  root.dataset.frame = "rounded"
  const win = appWindow()
  const sync = async () => {
    const edgeToEdge = (await win.isMaximized()) || (await win.isFullscreen())
    root.toggleAttribute("data-maximized", edgeToEdge)
  }
  await sync()
  await win.onResized(() => void sync())
}

export function appWindow() {
  return getCurrentWindow()
}
