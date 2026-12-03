#let d = json(bytes(sys.inputs.data))
#let ds = json(bytes(sys.inputs.at("design", default: "{}")))
#if "xml" in sys.inputs {
  pdf.attach(
    "factur-x.xml",
    sys.inputs.xml,
    relationship: "alternative",
    mime-type: "text/xml",
    description: "Factur-X/ZUGFeRD-Rechnung",
  )
}

// ---------- Design ----------
#let layout = ds.at("layout", default: "classic")
#let accent = rgb(ds.at("accent", default: "#1e4078"))
#let table-style = ds.at("tableStyle", default: "lines")
#let logo-pos = ds.at("logoPosition", default: "right")
#let show-header = ds.at("showHeader", default: true)
#let show-footer = ds.at("showFooter", default: true)
#let font = sys.inputs.at("font", default: "Source Sans 3")
#let muted = rgb("#555555")
#let compact = layout == "compact"
#let base-size = if compact { 9pt } else { 10pt }
#let tint = color.mix((accent, 9%), (white, 91%))

#let logo-data = sys.inputs.at("logo", default: none)
#let logo-format = sys.inputs.at("logo_format", default: "png")
// Modern: das Logo sitzt im Farbbalken, der höchstens bis kurz vor das Anschriftenfeld reicht.
#let logo-h = {
  let h = ds.at("logoHeightMm", default: 20) * 1mm
  if layout == "modern" { calc.min(h, 24mm) } else { h }
}
#let logo-img(h) = image(logo-data, format: logo-format, height: h, width: auto, fit: "contain")

#set document(
  title: d.title,
  author: d.seller_name,
  date: datetime(year: d.date.at(0), month: d.date.at(1), day: d.date.at(2)),
)
#set text(font: font, size: base-size, lang: "de", region: "de")
#set par(justify: false, leading: if compact { 0.5em } else { 0.55em })

// ---------- Seitenrahmen ----------
#let footer = context {
  let total = counter(page).final().first()
  set text(size: 7.5pt, fill: muted)
  if show-footer {
    line(length: 100%, stroke: 0.4pt + if layout == "modern" { accent } else { muted })
    v(-1mm)
    grid(
      columns: (1fr, 1fr, 1fr),
      column-gutter: 6mm,
      ..d.footer.map(col => col.join(linebreak())),
    )
  }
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

// Eigenes Briefpapier: Seite 1 und Folgeseiten (ohne Folgeseiten-Variante gilt Seite 1 überall).
#let lh-first = sys.inputs.at("letterhead_first", default: none)
#let lh-following = sys.inputs.at("letterhead_following", default: none)
#let letterhead = context {
  let first = counter(page).get().first() == 1
  let (data, fmt) = if not first and lh-following != none {
    (lh-following, sys.inputs.letterhead_following_format)
  } else if lh-first != none {
    (lh-first, sys.inputs.letterhead_first_format)
  } else { (none, none) }
  if data != none {
    place(top + left, image(data, format: fmt, width: 100%, height: 100%, fit: "contain"))
  }
}

#set page(
  paper: "a4",
  margin: (top: 20mm, bottom: 38mm, left: 25mm, right: 20mm),
  background: { letterhead; marks; watermark },
  footer: footer,
  footer-descent: 8mm,
)

// ---------- Briefkopf je Layout ----------
// Großes Logo rutscht nach oben in den Rand, damit es nie ins Anschriftenfeld (ab 25 mm) ragt.
#let logo-dy = calc.max(-12mm, -6mm - calc.max(0mm, logo-h - 20mm))

#let name-text = if layout == "minimal" {
  text(size: 9pt, weight: "semibold", tracking: 0.12em, fill: accent, upper(d.seller_name))
} else {
  text(size: if compact { 13pt } else { 14pt }, weight: "semibold", fill: accent, d.seller_name)
}

// Name und Logo teilen sich die Kopfzeile: Logo auf einer Seite, Name auf der anderen;
// mittiges Logo ersetzt den Namen (er steht weiterhin in Absenderzeile und Fußzeile).
// Klassisch mit Logo rechts setzt den Namen im Fließtext wie die Vorlage vor dem Design-Feature;
// sonst hält ein unsichtbarer Platzhalter dieselbe Höhe frei, damit der Rumpf nicht verrutscht.
#let name-in-flow = show-header and layout == "classic" and (logo-data == none or logo-pos == "right")
#let header-paper = {
  if logo-data != none {
    place(top + if logo-pos == "left" { left } else if logo-pos == "center" { center } else { right },
      dy: logo-dy, logo-img(logo-h))
  }
  if name-in-flow {
  } else if logo-data == none or logo-pos == "right" {
    place(top + left, name-text)
  } else if logo-pos == "left" {
    place(top + right, name-text)
  }
}

#let header-modern = {
  let bar-h = calc.max(28mm, logo-h + 12mm)
  place(top + left, dx: -25mm, dy: -20mm, rect(width: 210mm, height: bar-h, fill: accent, stroke: none))
  let mid = -20mm + bar-h / 2
  let name = text(size: 16pt, weight: "bold", fill: white, d.seller_name)
  let patch = if logo-data != none {
    box(fill: white, inset: 2.5mm, radius: 1.5mm, logo-img(logo-h))
  }
  if patch != none {
    let where = if logo-pos == "left" { left } else if logo-pos == "center" { center } else { right }
    place(top + where, dy: mid - logo-h / 2 - 2.5mm, patch)
  }
  if patch == none or logo-pos != "center" {
    let where = if patch != none and logo-pos == "left" { right } else if patch == none and logo-pos == "center" { center } else { left }
    place(top + where, dy: mid - 3mm, name)
  }
}

#if show-header {
  if layout == "modern" { header-modern } else { header-paper }
}
#if name-in-flow { name-text } else { hide(text(size: 14pt, weight: "semibold", d.seller_name)) }

// Anschriftenfeld DIN 5008 Form B: 20 mm links, 45 mm oben, 85 x 45 mm
#place(top + left, dx: -5mm, dy: 25mm, box(width: 85mm, height: 45mm, inset: (left: 5mm, top: 2mm), {
  text(size: 7pt, fill: muted, d.return_line)
  v(1mm)
  line(length: 75mm, stroke: 0.3pt + muted)
  v(2mm)
  set text(size: 10pt)
  d.buyer_lines.join(linebreak())
}))

// Informationsblock
#place(top + left, dx: 100mm, dy: 30mm, box(width: 65mm, grid(
  columns: (auto, 1fr),
  column-gutter: 3mm,
  row-gutter: if compact { 1.3mm } else { 1.6mm },
  ..d.info.map(((k, v)) => (text(fill: muted, k), align(right, v))).flatten(),
)))

#v(82mm)

#text(size: if compact { 12pt } else { 13pt }, weight: "semibold", fill: if layout == "modern" { accent } else { black }, d.title)
#v(if compact { 3mm } else { 4mm })
#if d.intro != "" [#d.intro #v(3mm)]

// ---------- Positionen ----------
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
#let rule = if layout == "minimal" { 0.4pt + muted } else { 0.6pt + accent }

#table(
  columns: if d.show_rate { (auto, 1fr, auto, auto, auto, auto, auto) } else { (auto, 1fr, auto, auto, auto, auto) },
  align: (col, _) => aligns.at(col),
  stroke: none,
  inset: (x: 2mm, y: if compact { 1.1mm } else { 1.6mm }),
  fill: (_, row) => if table-style == "striped" and row > 0 and calc.even(row) { tint } else { none },
  table.header(
    repeat: true,
    ..headers.map(h => text(weight: "semibold", fill: if table-style == "plain" { muted } else { black }, h)),
  ),
  ..if table-style != "plain" { (table.hline(stroke: rule),) } else { () },
  ..d.lines.map(l => {
    let kind = l.at("kind", default: "item")
    if kind == "heading" {
      return (table.cell(colspan: headers.len(), inset: (x: 2mm, top: 3mm, bottom: 1mm), text(weight: "semibold", l.title)),)
    }
    if kind == "text" {
      let body = if l.description == "" { l.title } else [#l.title \ #l.description]
      return (table.cell(colspan: headers.len(), text(fill: muted, body)),)
    }
    let title = if l.description == "" { l.title } else {
      [#l.title \ #text(size: base-size - 1.5pt, fill: muted, l.description)]
    }
    if l.at("optional", default: false) {
      title = [#title \ #text(size: base-size - 1.5pt, fill: muted, "optional")]
    }
    let cells = (l.pos, title, l.qty, l.unit, l.price)
    if d.show_rate { cells.push(l.rate) }
    cells.push(l.total)
    cells
  }).flatten(),
  ..if table-style == "lines" { (table.hline(stroke: 0.4pt + muted),) } else { () },
)

// ---------- Summen ----------
#v(2mm)
#align(right, box(width: 90mm, {
  set align(left)
  let row-grid(..cells) = grid(columns: (1fr, 28mm), column-gutter: 4mm, row-gutter: 1.8mm, ..cells)
  row-grid(
    [Nettobetrag], align(right, d.net_total),
    ..d.tax_lines.map(((k, v)) => (k, align(right, v))).flatten(),
  )
  v(1mm)
  if layout == "modern" {
    block(width: 100%, fill: accent, inset: (x: 2mm, y: 2mm), {
      set text(fill: white, weight: "bold")
      grid(columns: (1fr, 28mm), column-gutter: 2mm, [Gesamtbetrag], align(right, d.gross_total))
    })
  } else if layout == "minimal" {
    line(length: 100%, stroke: 0.4pt + muted)
    v(0.5mm)
    row-grid(text(weight: "semibold")[Gesamtbetrag], align(right, text(weight: "semibold", fill: accent, d.gross_total)))
  } else {
    line(length: 100%, stroke: 0.6pt + accent)
    v(0.5mm)
    row-grid(text(weight: "semibold")[Gesamtbetrag], align(right, text(weight: "semibold", d.gross_total)))
  }
}))

#if d.at("deductions", default: ()).len() > 0 {
  v(4mm)
  text(weight: "semibold")[Abzüglich Abschläge]
  v(1mm)
  table(
    columns: (1fr, 24mm, 32mm, 24mm),
    stroke: none,
    inset: (x: 0mm, y: 1.2mm),
    column-gutter: 3mm,
    align: (left, right, right, right),
    text(fill: muted)[Abschlag], text(fill: muted)[Netto], text(fill: muted)[USt], text(fill: muted)[Brutto],
    ..d.deductions.map(r => (r.label, r.net, r.tax.map(v => [#v]).join(linebreak()), r.gross)).flatten(),
  )
  align(right, box(width: 90mm, {
    line(length: 100%, stroke: 0.6pt + accent)
    v(0.5mm)
    grid(columns: (1fr, 28mm), column-gutter: 4mm, text(weight: "bold")[Zahlbetrag], align(right, text(weight: "bold", d.amount_due)))
  }))
}
#if d.at("payment_plan", default: ()).len() > 0 {
  v(4mm)
  text(weight: "semibold")[Zahlungsplan]
  v(1mm)
  grid(columns: (1fr, auto), column-gutter: 4mm, row-gutter: 1.8mm, ..d.payment_plan.map(((k, v)) => (k, align(right, v))).flatten())
}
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
      stroke: if layout == "minimal" { none } else { 0.6pt + muted },
      fill: if layout == "minimal" { tint } else { none },
      inset: 3mm,
      grid(
        columns: if p.qr != none { (1fr, 24mm) } else { (1fr,) },
        column-gutter: 3mm,
        [
          #text(weight: "semibold", p.label) \
          #set text(size: base-size - 1.5pt)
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

// ---------- Stundennachweis ----------
#let report = d.at("time_report", default: none)
#if report != none {
  pagebreak()
  text(size: base-size + 4pt, weight: "bold", report.title)
  if report.subtitle != "" { linebreak(); text(fill: muted, report.subtitle) }
  v(4mm)
  let cols = if report.show_service { (22mm, 42mm, 1fr, 16mm) } else { (22mm, 1fr, 16mm) }
  let heads = if report.show_service { ("Datum", "Leistung", "Notiz", "Dauer") } else { ("Datum", "Notiz", "Dauer") }
  let rows = report.rows.map(r => if report.show_service { r } else { (r.at(0), r.at(2), r.at(3)) })
  table(
    columns: cols,
    align: (col, _) => if col == cols.len() - 1 { right } else { left },
    stroke: none,
    inset: (x: 2mm, y: if compact { 1.1mm } else { 1.4mm }),
    fill: (_, row) => if table-style == "striped" and row > 0 and calc.even(row) { tint } else { none },
    table.header(..heads.map(h => text(weight: "semibold", h))),
    table.hline(stroke: rule),
    ..rows.flatten(),
    table.hline(stroke: 0.4pt + muted),
  )
  v(2mm)
  align(right, box(width: 80mm, {
    set align(left)
    grid(
      columns: (1fr, 20mm),
      column-gutter: 4mm,
      row-gutter: 1.8mm,
      ..report.groups.map(((k, v)) => (k, align(right, v))).flatten(),
      text(weight: "semibold")[Gesamt], align(right, text(weight: "semibold", report.total)),
    )
  }))
  if report.note != none {
    v(3mm)
    text(size: base-size - 1pt, fill: muted, report.note)
  }
}
