import { getContext, setContext } from "svelte"
import type { BillingsApi } from "./api/client"
import type { RunningTimer } from "./api/generated/RunningTimer"
import { toast } from "./toast"

const DAY_MS = 24 * 60 * 60 * 1000

export function createTimer(api: BillingsApi) {
  let running = $state<RunningTimer | null>(null)
  let now = $state(Date.now())
  let changes = $state(0)
  let tick: ReturnType<typeof setInterval> | undefined

  function follow() {
    clearInterval(tick)
    tick = running ? setInterval(() => (now = Date.now()), 1000) : undefined
  }

  async function refresh() {
    running = await api.timeRunning()
    now = Date.now()
    follow()
  }

  return {
    get running() {
      return running
    },
    /// Zählt Starts und Stopps, damit Seiten ihre Zeitliste neu laden.
    get changes() {
      return changes
    },
    get elapsedSeconds() {
      if (!running?.entry.runningSince) return 0
      return Math.max(0, Math.floor((now - Date.parse(running.entry.runningSince)) / 1000))
    },
    refresh,
    async start(projectId: string) {
      await api.timeStart(projectId)
      changes++
      await refresh()
    },
    async stop() {
      const since = running?.entry.runningSince
      const stopped = await api.timeStop()
      // billings-core begrenzt einen Eintrag auf 24 Stunden; das soll niemand übersehen.
      if (stopped && since && Date.now() - Date.parse(since) > DAY_MS) {
        toast("Timer auf 24 Stunden begrenzt – bitte die Dauer prüfen")
      }
      changes++
      await refresh()
    },
    destroy() {
      clearInterval(tick)
    },
  }
}

export type Timer = ReturnType<typeof createTimer>

const key = Symbol("timer")

export function setTimer(timer: Timer) {
  setContext(key, timer)
}

export function useTimer(): Timer {
  return getContext<Timer>(key)
}

export function formatClock(seconds: number): string {
  const h = Math.floor(seconds / 3600)
  const m = Math.floor((seconds % 3600) / 60)
  const s = seconds % 60
  return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`
}
