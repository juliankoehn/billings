import type { DownloadEvent } from "@tauri-apps/plugin-updater"

export type UpdatePhase =
  | { kind: "idle" }
  | { kind: "downloading"; version: string; received: number; total: number | null }
  | { kind: "installing"; version: string }
  | { kind: "ready"; version: string }
  | { kind: "failed"; version: string; message: string }

export interface UpdateLike {
  version: string
  download(onEvent?: (event: DownloadEvent) => void): Promise<void>
  install(): Promise<void>
}

export type UpdateState = ReturnType<typeof createUpdateState>

export function createUpdateState() {
  let phase = $state<UpdatePhase>({ kind: "idle" })
  return {
    get phase() {
      return phase
    },
    set phase(next: UpdatePhase) {
      phase = next
    },
    dismiss() {
      phase = { kind: "idle" }
    },
  }
}

export async function runUpdate(
  check: () => Promise<UpdateLike | null>,
  state: UpdateState,
  guardClose: () => Promise<() => void>,
): Promise<void> {
  const update = await check()
  if (!update) return
  const version = update.version
  let release: (() => void) | null = null
  try {
    let received = 0
    let total: number | null = null
    state.phase = { kind: "downloading", version, received, total }
    await update.download((e) => {
      if (e.event === "Started") total = e.data.contentLength ?? null
      else if (e.event === "Progress") received += e.data.chunkLength
      else return
      state.phase = { kind: "downloading", version, received, total }
    })
    release = await guardClose()
    state.phase = { kind: "installing", version }
    await update.install()
    state.phase = { kind: "ready", version }
  } catch (e) {
    state.phase = { kind: "failed", version, message: e instanceof Error ? e.message : String(e) }
    throw e
  } finally {
    release?.()
  }
}
