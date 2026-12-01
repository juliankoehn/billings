#let d = json(bytes(sys.inputs.data))
#if "xml" in sys.inputs {
  pdf.attach(
    "factur-x.xml",
    sys.inputs.xml,
    relationship: "alternative",
    mime-type: "text/xml",
    description: "Factur-X/ZUGFeRD-Rechnung",
  )
}
#let logo = sys.inputs.at("logo", default: none)
#let accent = rgb("#1e4078")
#let muted = rgb("#555555")

#set document(
  title: d.title,
  author: d.seller_name,
  date: datetime(year: d.date.at(0), month: d.date.at(1), day: d.date.at(2)),
)
#set text(font: "Source Sans 3", size: 10pt, lang: "de", region: "de")
#set par(justify: false, leading: 0.55em)

#let footer = context {
  let total = counter(page).final().first()
  set text(size: 7.5pt, fill: muted)
  line(length: 100%, stroke: 0.4pt + muted)
  v(-1mm)
  grid(
    columns: (1fr, 1fr, 1fr),
    column-gutter: 6mm,
    ..d.footer.map(col => col.join(linebreak())),
  )
  if total > 1 {
    v(-2mm)
    align(right)[Seite #counter(page).get().first() von #total]
  }
}

#let marks = {
  let m(y, w) = place(top + left, dx: 4mm, dy: y, line(length: w, stroke: 0.4pt + muted))
  m(105mm, 5mm)
  m(148.5mm, 7mm)
  m(210mm, 5mm)
}

#let watermark = if d.draft {
  place(center + horizon, rotate(-35deg, text(size: 110pt, weight: "bold", fill: rgb("#e6e6e6"), "ENTWURF")))
}

#set page(
  paper: "a4",
  margin: (top: 20mm, bottom: 38mm, left: 25mm, right: 20mm),
  background: { marks; watermark },
  footer: footer,
  footer-descent: 8mm,
)

// Briefkopf
#if logo != none {
  place(top + right, dy: -6mm, image(logo, format: sys.inputs.at("logo_format", default: "png"), height: 20mm, fit: "contain"))
}
#text(size: 14pt, weight: "semibold", fill: accent, d.seller_name)

// Anschriftenfeld DIN 5008 Form B: 20 mm links, 45 mm oben, 85 x 45 mm
#place(top + left, dx: -5mm, dy: 25mm, box(width: 85mm, height: 45mm, inset: (left: 5mm, top: 2mm), {
  text(size: 7pt, fill: muted, d.return_line)
  v(1mm)
  line(length: 75mm, stroke: 0.3pt + muted)
  v(2mm)
  d.buyer_lines.join(linebreak())
}))

// Informationsblock
#place(top + left, dx: 100mm, dy: 30mm, box(width: 65mm, grid(
  columns: (auto, 1fr),
  column-gutter: 3mm,
  row-gutter: 1.6mm,
  ..d.info.map(((k, v)) => (text(fill: muted, k), align(right, v))).flatten(),
)))

#v(82mm)

#text(size: 13pt, weight: "semibold", d.title)
#v(4mm)
#if d.intro != "" [#d.intro #v(3mm)]

#let headers = if d.show_rate {
  ("Pos.", "Bezeichnung", "Menge", "Einheit", "Einzelpreis €", "USt", "Gesamt €")
} else {
  ("Pos.", "Bezeichnung", "Menge", "Einheit", "Einzelpreis €", "Gesamt €")
}
#let aligns = if d.show_rate {
  (left, left, right, left, right, right, right)
} else {
  (left, left, right, left, right, right)
}

#table(
  columns: if d.show_rate { (auto, 1fr, auto, auto, auto, auto, auto) } else { (auto, 1fr, auto, auto, auto, auto) },
  align: (col, _) => aligns.at(col),
  stroke: none,
  inset: (x: 2mm, y: 1.6mm),
  table.header(
    repeat: true,
    ..headers.map(h => text(weight: "semibold", h)),
  ),
  table.hline(stroke: 0.6pt + accent),
  ..d.lines.map(l => {
    let title = if l.description == "" { l.title } else {
      [#l.title \ #text(size: 8.5pt, fill: muted, l.description)]
    }
    let cells = (l.pos, title, l.qty, l.unit, l.price)
    if d.show_rate { cells.push(l.rate) }
    cells.push(l.total)
    cells
  }).flatten(),
  table.hline(stroke: 0.4pt + muted),
)

#v(2mm)
#align(right, box(width: 90mm, {
  set align(left)
  let row-grid(..cells) = grid(columns: (1fr, 28mm), column-gutter: 4mm, row-gutter: 1.8mm, ..cells)
  row-grid(
    [Nettobetrag], align(right, d.net_total),
    ..d.tax_lines.map(((k, v)) => (k, align(right, v))).flatten(),
  )
  v(1mm)
  line(length: 100%, stroke: 0.6pt + accent)
  v(0.5mm)
  row-grid(text(weight: "semibold")[Gesamtbetrag], align(right, text(weight: "semibold", d.gross_total)))
}))

#v(5mm)
#if d.tax_note != none [#d.tax_note #v(2mm)]
#d.payment_text

#if d.payments.len() > 0 {
  v(3mm)
  let qrs = sys.inputs.at("qrs", default: ())
  block(breakable: false, grid(
    columns: (1fr,) * calc.min(d.payments.len(), 2),
    column-gutter: 6mm,
    row-gutter: 4mm,
    ..d.payments.map(p => block(
      width: 100%,
      stroke: 0.6pt + muted,
      inset: 3mm,
      grid(
        columns: if p.qr != none { (1fr, 24mm) } else { (1fr,) },
        column-gutter: 3mm,
        [
          #text(weight: "semibold", p.label) \
          #set text(size: 8.5pt)
          #p.lines.join(linebreak())
        ],
        ..if p.qr != none {
          (align(center, [
            #image(qrs.at(p.qr), format: "svg", width: 22mm)
            #v(-1mm)
            #text(size: 6.5pt, fill: muted, p.qr_caption)
          ]),)
        } else { () },
      ),
    )),
  ))
}
#if d.closing != "" [#v(4mm) #d.closing]
