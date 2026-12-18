import { createActivityCenter, MINUTE } from "./activities.svelte"
import { createFakeApi } from "./api/fake"

const today = "2026-12-01"

async function setup() {
  const api = createFakeApi({ today, now: `${today}T09:00` })
  const call = (await api.activityTypesList()).find((t) => t.systemKey === "call")!
  const plan = (subject: string, dueTime: string | null, remindOffsetMinutes: number | null) =>
    api.activitiesCreate({ typeId: call.id, subject, description: "", dueDate: today, dueTime, remindOffsetMinutes, done: false, links: [] })
  return { api, plan }
}

beforeEach(() => vi.useFakeTimers())
afterEach(() => vi.useRealTimers())

test("reminder loop notifies due activities once and repeats every minute", async () => {
  const { api, plan } = await setup()
  await plan("Rückruf Müller", "09:00", 0)
  await plan("Später", "11:00", 15)
  await plan("Ohne Erinnerung", "08:00", null)
  const counts = vi.spyOn(api, "activitiesCounts")
  const center = createActivityCenter(api)
  center.start()
  await vi.advanceTimersByTimeAsync(0)
  expect(api.calls.notificationShow).toEqual([["Aktivität fällig", "Anruf: Rückruf Müller – 09:00"]])
  expect((await api.activitiesDueReminders()).length).toBe(0)
  expect(center.overdue).toBe(1)

  const before = counts.mock.calls.length
  await plan("Sofort", null, 60)
  await vi.advanceTimersByTimeAsync(MINUTE)
  expect(counts.mock.calls.length).toBe(before + 1)
  expect(api.calls.notificationShow).toHaveLength(2)
  expect(api.calls.notificationShow[1]).toEqual(["Aktivität fällig", "Anruf: Sofort – 01.12.2026"])

  await vi.advanceTimersByTimeAsync(MINUTE)
  expect(api.calls.notificationShow).toHaveLength(2)
  center.destroy()
  await vi.advanceTimersByTimeAsync(5 * MINUTE)
  expect(counts.mock.calls.length).toBe(before + 2)
})

test("a failing notification does not mark the activity reminded", async () => {
  const { api, plan } = await setup()
  const a = await plan("Rückruf", "09:00", 0)
  api.notificationShow = async () => {
    throw new Error("kein Benachrichtigungsdienst")
  }
  const center = createActivityCenter(api)
  center.start()
  await vi.advanceTimersByTimeAsync(0)
  expect((await api.activitiesGet(a.id)).remindedAt).toBeNull()
  center.destroy()
})
