import { formatDuration, parseDuration } from "./duration"

test.each([
  ["1:30", 90],
  ["0:05", 5],
  ["1,5", 90],
  ["1.5", 90],
  ["90m", 90],
  ["90 min", 90],
  ["2h", 120],
  ["2", 120],
  ["1h 15m", 75],
  [" 0,25 ", 15],
])("parses %s as %i minutes", (input, minutes) => {
  expect(parseDuration(input)).toBe(minutes)
})

test.each(["", "abc", "0", "1:75", "-1", "25:00"])("rejects %s", (input) => {
  expect(parseDuration(input)).toBeNull()
})

test("formats minutes as h:mm", () => {
  expect(formatDuration(90)).toBe("1:30 h")
  expect(formatDuration(5)).toBe("0:05 h")
  expect(formatDuration(600)).toBe("10:00 h")
})
