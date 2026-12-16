#let d = json(bytes(sys.inputs.data))
#let font = sys.inputs.at("font", default: "Source Sans 3")
#let accent = rgb(sys.inputs.at("accent", default: "#1e4078"))
#let muted = rgb("#555555")

#set document(
  title: d.title,
  author: d.company,
  date: datetime(year: d.date.at(0), month: d.date.at(1), day: d.date.at(2)),
)
#set text(font: font, size: 9.5pt, lang: "de", region: "de")
#set page(
  paper: "a4",
  margin: (x: 18mm, top: 18mm, bottom: 20mm),
  footer: context [
    #set text(size: 8pt, fill: muted)
    #d.company #h(1fr) Seite #counter(page).display() von #counter(page).final().first()
  ],
)

#text(size: 8.5pt, fill: muted, d.company)
#v(1mm)
#text(size: 16pt, weight: "bold", fill: accent, d.title)
#v(1mm)
#text(fill: muted)[#d.basis #if d.filters.len() > 0 [ · #d.filters.join(" · ")] · #d.created]
#v(5mm)

#let rule-table(columns, align, header, rows) = table(
  columns: columns,
  align: align,
  stroke: (x, y) => if y == 0 { (bottom: 0.6pt + accent) } else { (bottom: 0.3pt + rgb("#dddddd")) },
  inset: (x: 1.5mm, y: 1.6mm),
  table.header(..header.map(h => text(weight: "semibold", h))),
  ..rows.flatten(),
)

#grid(
  columns: d.totals.len(),
  column-gutter: 4mm,
  ..d.totals.map(((k, v)) => block(width: 100%, inset: (y: 1mm), [
    #text(size: 8pt, fill: muted, k) \
    #text(size: 12pt, weight: "semibold", v)
  ])),
)
#if d.note != none [#v(1mm) #text(size: 8pt, fill: muted, d.note)]

#v(6mm)
#if d.empty {
  text(fill: muted)[Keine Buchungen in diesem Zeitraum]
} else {
  text(weight: "semibold", size: 11pt, d.group_title)
  v(2mm)
  rule-table(
    (1fr, auto, auto, auto, auto),
    (left, right, right, right, right),
    ("Name", "Netto", "Stunden", "Anteil", "Anzahl"),
    d.groups,
  )
  if d.bookings != none {
    v(6mm)
    text(weight: "semibold", size: 11pt)[Buchungen]
    v(2mm)
    rule-table(
      (auto, auto, 1fr, auto, 1.4fr, auto),
      (left, left, left, left, left, right),
      ("Datum", "Rechnung", "Kunde", "Leistung", "Bezeichnung", "Netto"),
      d.bookings,
    )
  }
}
