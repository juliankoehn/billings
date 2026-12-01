import type { DownloadEvent } from "@tauri-apps/plugin-updater"
import { createUpdateState, runUpdate, type UpdateLike } from "./update.svelte"

function fakeUpdate(opts: { failInstall?: boolean } = {}) {
  let emit: (e: DownloadEvent) => void = () => {}
  let finishDownload: () => void = () => {}
  let finishInstall: () => void = () => {}
  const update: UpdateLike = {
    version: "0.2.0",
    download: (onEvent) => {
      emit = onEvent!
      return new Promise((resolve) => (finishDownload = resolve))
    },
    install: () =>
      new Promise((resolve, reject) => (finishInstall = () => (opts.failInstall ? reject(new Error("kein Platz")) : resolve()))),
  }
  return { update, emit: (e: DownloadEvent) => emit(e), finishDownload: () => finishDownload(), finishInstall: () => finishInstall() }
}

const flush = () => new Promise((r) => setTimeout(r, 0))

test("walks through download, install and ready", async () => {
  const state = createUpdateState()
  const fake = fakeUpdate()
  const guard = { active: false }
  const done = runUpdate(async () => fake.update, state, async () => {
    guard.active = true
    return () => (guard.active = false)
  })
  await flush()
  fake.emit({ event: "Started", data: { contentLength: 200 } })
  fake.emit({ event: "Progress", data: { chunkLength: 50 } })
  expect(state.phase).toEqual({ kind: "downloading", version: "0.2.0", received: 50, total: 200 })
  expect(guard.active).toBe(false)

  fake.emit({ event: "Finished" })
  fake.finishDownload()
  await flush()
  expect(state.phase).toEqual({ kind: "installing", version: "0.2.0" })
  expect(guard.active).toBe(true)

  fake.finishInstall()
  await done
  expect(state.phase).toEqual({ kind: "ready", version: "0.2.0" })
  expect(guard.active).toBe(false)
})

test("no update leaves the notice hidden", async () => {
  const state = createUpdateState()
  await runUpdate(async () => null, state, async () => () => {})
  expect(state.phase).toEqual({ kind: "idle" })
})

test("a failed check stays silent", async () => {
  const state = createUpdateState()
  await expect(runUpdate(async () => Promise.reject(new Error("offline")), state, async () => () => {})).rejects.toThrow("offline")
  expect(state.phase).toEqual({ kind: "idle" })
})

test("a failed install is shown and releases the close guard", async () => {
  const state = createUpdateState()
  const fake = fakeUpdate({ failInstall: true })
  const guard = { active: false }
  const done = runUpdate(async () => fake.update, state, async () => {
    guard.active = true
    return () => (guard.active = false)
  })
  await flush()
  fake.finishDownload()
  await flush()
  fake.finishInstall()
  await expect(done).rejects.toThrow("kein Platz")
  expect(state.phase).toEqual({ kind: "failed", version: "0.2.0", message: "kein Platz" })
  expect(guard.active).toBe(false)
})
