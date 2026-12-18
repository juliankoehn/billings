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
  expect((await api.activitiesDueReminders()).reminders.length).toBe(0)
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

test("a failing notification still marks reminded, warns once and does not block the others", async () => {
  const { api, plan } = await setup()
  const a = await plan("Rückruf", "09:00", 0)
  const b = await plan("Termin", "09:00", 0)
  const shown: string[] = []
  api.notificationShow = async (_title: string, body: string) => {
    shown.push(body)
    throw new Error("kein Benachrichtigungsdienst")
  }
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
  const center = createActivityCenter(api)
  center.start()
  await vi.advanceTimersByTimeAsync(0)
  expect(shown).toHaveLength(2)
  expect((await api.activitiesGet(a.id)).remindedAt).not.toBeNull()
  expect((await api.activitiesGet(b.id)).remindedAt).not.toBeNull()
  await vi.advanceTimersByTimeAsync(2 * MINUTE)
  expect(shown).toHaveLength(2)
  expect(warn).toHaveBeenCalledTimes(1)
  warn.mockRestore()
  center.destroy()
})

test("a failing markReminded does not show the same reminder again", async () => {
  const { api, plan } = await setup()
  await plan("Rückruf", "09:00", 0)
  api.activitiesMarkReminded = async () => {
    throw new Error("Datenbank gesperrt")
  }
  const center = createActivityCenter(api)
  center.start()
  await vi.advanceTimersByTimeAsync(0)
  await vi.advanceTimersByTimeAsync(3 * MINUTE)
  expect(api.calls.notificationShow).toHaveLength(1)
  center.destroy()
})

test("a rescheduled activity reminds again in the same session", async () => {
  const { api, plan } = await setup()
  const a = await plan("Rückruf", "09:00", 0)
  api.activitiesMarkReminded = async () => {
    throw new Error("Datenbank gesperrt")
  }
  const center = createActivityCenter(api)
  center.start()
  await vi.advanceTimersByTimeAsync(0)
  await api.activitiesReschedule(a.id, today, "08:30")
  await vi.advanceTimersByTimeAsync(MINUTE)
  expect(api.calls.notificationShow).toHaveLength(2)
  center.destroy()
})

test("stale reminders give one summary notification", async () => {
  const api = createFakeApi({ today, now: `${today}T09:00` })
  const call = (await api.activityTypesList()).find((t) => t.systemKey === "call")!
  for (const dueDate of ["2026-11-20", "2026-11-25"])
    await api.activitiesCreate({ typeId: call.id, subject: "Alt", description: "", dueDate, dueTime: "09:00", remindOffsetMinutes: 0, done: false, links: [] })
  const center = createActivityCenter(api)
  center.start()
  await vi.advanceTimersByTimeAsync(0)
  expect(api.calls.notificationShow).toEqual([["Verpasste Erinnerungen", "2 verpasste Erinnerungen"]])
  await vi.advanceTimersByTimeAsync(MINUTE)
  expect(api.calls.notificationShow).toHaveLength(1)
  center.destroy()
})

test("every minute bumps the shared minute so lists reload", async () => {
  const { api } = await setup()
  const center = createActivityCenter(api)
  center.start()
  await vi.advanceTimersByTimeAsync(0)
  const first = center.minute
  await vi.advanceTimersByTimeAsync(MINUTE)
  expect(center.minute).toBe(first + 1)
  center.destroy()
  await vi.advanceTimersByTimeAsync(MINUTE)
  expect(center.minute).toBe(first + 1)
})
