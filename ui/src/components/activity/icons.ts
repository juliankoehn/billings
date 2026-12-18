import {
  BellIcon,
  CalendarIcon,
  ClockIcon,
  CoffeeIcon,
  FileTextIcon,
  FlagIcon,
  HandshakeIcon,
  MailIcon,
  MapPinIcon,
  MessageSquareIcon,
  PhoneIcon,
  PresentationIcon,
  SendIcon,
  SquareCheckIcon,
  StarIcon,
  StickyNoteIcon,
  UsersIcon,
  VideoIcon,
} from "@lucide/svelte"

/** Feste Auswahl für Aktivitätstypen; der Name ist der Lucide-Name, den der Core speichert. */
export const ACTIVITY_ICONS = {
  phone: { label: "Telefon", icon: PhoneIcon },
  calendar: { label: "Kalender", icon: CalendarIcon },
  "check-square": { label: "Haken", icon: SquareCheckIcon },
  mail: { label: "Brief", icon: MailIcon },
  flag: { label: "Fahne", icon: FlagIcon },
  "sticky-note": { label: "Notizzettel", icon: StickyNoteIcon },
  users: { label: "Personen", icon: UsersIcon },
  video: { label: "Video", icon: VideoIcon },
  "map-pin": { label: "Ort", icon: MapPinIcon },
  "message-square": { label: "Nachricht", icon: MessageSquareIcon },
  send: { label: "Senden", icon: SendIcon },
  "file-text": { label: "Dokument", icon: FileTextIcon },
  presentation: { label: "Präsentation", icon: PresentationIcon },
  handshake: { label: "Handschlag", icon: HandshakeIcon },
  coffee: { label: "Kaffee", icon: CoffeeIcon },
  clock: { label: "Uhr", icon: ClockIcon },
  bell: { label: "Glocke", icon: BellIcon },
  star: { label: "Stern", icon: StarIcon },
} as const

export type ActivityIconName = keyof typeof ACTIVITY_ICONS

// Unbekannte Namen (z. B. aus einer neueren Version) bekommen den Haken.
export const iconFor = (name: string) => (ACTIVITY_ICONS[name as ActivityIconName] ?? ACTIVITY_ICONS["check-square"]).icon

export const ICON_ITEMS = Object.entries(ACTIVITY_ICONS).map(([value, { label }]) => ({ value, label }))
