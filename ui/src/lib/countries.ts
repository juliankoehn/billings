export const countries: { value: string; label: string }[] = [
  ["DE", "Deutschland"], ["AT", "Österreich"], ["CH", "Schweiz"], ["BE", "Belgien"], ["BG", "Bulgarien"],
  ["CY", "Zypern"], ["CZ", "Tschechien"], ["DK", "Dänemark"], ["EE", "Estland"], ["ES", "Spanien"],
  ["FI", "Finnland"], ["FR", "Frankreich"], ["GR", "Griechenland"], ["HR", "Kroatien"], ["HU", "Ungarn"],
  ["IE", "Irland"], ["IT", "Italien"], ["LT", "Litauen"], ["LU", "Luxemburg"], ["LV", "Lettland"],
  ["MT", "Malta"], ["NL", "Niederlande"], ["PL", "Polen"], ["PT", "Portugal"], ["RO", "Rumänien"],
  ["SE", "Schweden"], ["SI", "Slowenien"], ["SK", "Slowakei"], ["GB", "Vereinigtes Königreich"],
  ["NO", "Norwegen"], ["LI", "Liechtenstein"], ["US", "Vereinigte Staaten"],
].map(([value, label]) => ({ value, label }))

export const taxModeLabels = {
  domestic: "Inland",
  euReverseCharge: "EU-Unternehmen (Reverse Charge)",
  thirdCountry: "Drittland",
} as const
