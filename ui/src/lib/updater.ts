import { relaunch } from "@tauri-apps/plugin-process"
import { check } from "@tauri-apps/plugin-updater"
import type { BillingsApi } from "./api/client"
import { isDesktop } from "./desktop"
import { toast } from "./toast"

const SIX_HOURS = 6 * 60 * 60 * 1000

async function run() {
  const update = await check()
  if (!update) return
  await update.downloadAndInstall()
  toast(`Update auf Version ${update.version} installiert`, {
    description: "Wird beim nächsten Start aktiv.",
    action: { label: "Jetzt neu starten", onAction: () => void relaunch() },
  })
}

export async function startAutoUpdate(api: BillingsApi) {
  if (!isDesktop || import.meta.env.DEV) return
  if (!(await api.appUpdateAllowed().catch(() => false))) return
  const attempt = () => run().catch((e) => console.warn("Update-Prüfung fehlgeschlagen", e))
  await attempt()
  setInterval(attempt, SIX_HOURS)
}
