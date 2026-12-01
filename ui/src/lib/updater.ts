import { relaunch } from "@tauri-apps/plugin-process"
import { check } from "@tauri-apps/plugin-updater"
import type { BillingsApi } from "./api/client"
import { appWindow, isDesktop } from "./desktop"
import { runUpdate, type UpdateState } from "./update.svelte"

const SIX_HOURS = 6 * 60 * 60 * 1000

// Every close request is refused while the guard is up, so Tauri never needs the destroy permission.
async function guardClose(): Promise<() => void> {
  return appWindow().onCloseRequested((event) => event.preventDefault())
}

export function restartApp() {
  void relaunch()
}

export async function startAutoUpdate(api: BillingsApi, state: UpdateState) {
  if (!isDesktop || import.meta.env.DEV) return
  if (!(await api.appUpdateAllowed().catch(() => false))) return
  let timer: ReturnType<typeof setInterval> | undefined
  const phase = () => state.phase.kind
  const attempt = async () => {
    if (phase() !== "idle") return
    await runUpdate(check, state, guardClose).catch((e) => console.warn("Update fehlgeschlagen", e))
    if (phase() === "ready") clearInterval(timer)
  }
  await attempt()
  if (phase() !== "ready") timer = setInterval(() => void attempt(), SIX_HOURS)
}
