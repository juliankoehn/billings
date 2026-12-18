# Eigene Felder

Mit eigenen Feldern erweiterst du Firmen, Kontakte, Projekte, Angebote, Rechnungen, Artikel und Aktivitäten um Angaben, die Billings nicht von Haus aus kennt: eine Kostenstelle, eine Bestellreferenz, eine Größe in cm. Jedes Feld bekommt eine echte Spalte in der Datenbank, taucht in den Formularen unter „Weitere Angaben“ auf, lässt sich in Listen als Spalte zeigen und filtern und kann auf Dokumenten erscheinen.

Verwaltet werden die Felder unter **Einstellungen › Datenmodell**. Links wählst du das Modell (Firma, Kontakt, Projekt, Angebot, Rechnung, Artikel, Aktivität). Rechts stehen die gesperrten Systemfelder und darunter deine eigenen Felder. Die Systemfelder lassen sich nicht ändern. Bei Firma und Kontakt steht darüber der Abschnitt „Status“, unter den Modellen der Abschnitt „Tags“ (siehe [crm.md](crm.md)).

Firma und Kontakt sind getrennte Modelle: Ein Feld gilt entweder für Firmen oder für Kontakte. Brauchst du dieselbe Angabe bei beiden, legst du sie in beiden Modellen an; mit gleichem Schlüssel lösen `{kunde.…}` und `{ansprechpartner.…}` sie bei beiden Arten auf. Technisch liegen beide in `customers`/`customers_x` (Modell `customer` mit festem `applies_to`); die API spricht von `company` und `person`.

## Feld anlegen

1. Modell wählen, **Feld hinzufügen**.
2. **Beschriftung** eingeben. Der **Schlüssel** wird daraus abgeleitet (aus „Größe (cm)“ wird `groesse_cm`) und lässt sich anpassen. Er wird in Platzhaltern wie `{kunde.groesse_cm}` verwendet und ist je Modell eindeutig (Firma und Kontakt getrennt).
3. **Typ** wählen. Bei Auswahl und Mehrfachauswahl legst du mit **Option hinzufügen** die Optionen an, bei Verknüpfung wählst du unter **Verknüpft mit** das Modell.
4. Mit **Pflichtfeld** erzwingst du eine Eingabe (bei Ja/Nein gilt auch „Nein“ als Eingabe), mit **Auf Dokumenten zeigen** erscheint das Feld auf Angeboten, Auftragsbestätigungen und Rechnungen (nicht bei Artikeln und Aktivitäten).
5. **Feld anlegen**.

Pro Modell sind höchstens 100 eigene Felder möglich; archivierte zählen mit. Die Reihenfolge änderst du per Ziehen am Griff oder mit den Pfeilen „nach oben“ und „nach unten“.

## Typen

| Typ | Eingabe und Anzeige |
|---|---|
| Text, Langer Text | Freitext, einzeilig oder mehrzeilig |
| Zahl | Deutsche Eingabe, `1,5` und `1.234,50` werden als 1,5 und 1234,50 gespeichert |
| Betrag | Wie Zahl, auf Dokumenten wie ein Geldbetrag mit Währung |
| Datum | Auf Dokumenten als `TT.MM.JJJJ` |
| Ja/Nein | Auf Dokumenten „Ja“ oder „Nein“ |
| Auswahl | Eine Option, auf Dokumenten ihre Beschriftung |
| Mehrfachauswahl | Mehrere Optionen, auf Dokumenten mit „, “ getrennt |
| E-Mail | Wird auf das Format einer E-Mail-Adresse geprüft |
| Telefon | Freitext ohne Prüfung |
| Link | Nur Adressen mit `http://` oder `https://`; in der App anklickbar |
| Verknüpfung | Verweist auf einen Datensatz eines Modells, auf Dokumenten steht dessen Anzeigename; ein gelöschtes Ziel erscheint als „(gelöscht)“ |

Einzelne Optionen kannst du mit **Ausgeblendet** aus der Auswahl nehmen, ohne bestehende Werte zu verlieren.

## Platzhalter in Dokumenttexten

In Einleitungs- und Schlusstexten fügst du Werte mit **Feld einfügen** ein. Das Menü setzt den Platzhalter an die Cursorposition.

| Platzhalter | Gilt in |
|---|---|
| `{kunde.<schlüssel>}` | Rechnungs-, Angebots- und AB-Texten; Werte des Empfängers (Firmenfeld bei einer Firma, Kontaktfeld bei einem Privatkontakt) |
| `{ansprechpartner.name}`, `{ansprechpartner.email}`, `{ansprechpartner.telefon}`, `{ansprechpartner.position}` | Rechnungs-, Angebots- und AB-Texten; feste Werte des Ansprechpartners (Telefon fällt auf Mobil zurück) |
| `{ansprechpartner.<schlüssel>}` | Rechnungs-, Angebots- und AB-Texten; eigene Kontaktfelder des Ansprechpartners |
| `{projekt.<schlüssel>}` | Rechnungs-, Angebots- und AB-Texten |
| `{rechnung.<schlüssel>}` | Rechnungstexten |
| `{angebot.<schlüssel>}` | Angebots- und AB-Texten |

`{Nummer}` und `{Datum}` funktionieren wie bisher. Das Menü zeigt die Gruppen „Empfänger“, „Ansprechpartner“ (feste Werte und Felder, die für Kontakte gelten), „Projekt“ sowie „Rechnung“ bzw. „Angebot“. Ohne Ansprechpartner auf dem Dokument sind die `{ansprechpartner.…}`-Platzhalter leer. `{artikel.…}` gibt es nicht: Artikelfelder bleiben in dieser Stufe intern (siehe Grenzen). Aktivitätsfelder haben keine Platzhalter.

- Ist der Wert eines Platzhalters leer, entfällt die ganze Zeile.
- Ein unbekannter Platzhalter wird im Editor als „Unbekanntes Feld: …“ bzw. „Unbekannte Felder: …“ markiert und verhindert das Stellen der Rechnung bzw. das Abschließen und die Annahme des Angebots.
- Ändert sich der Schlüssel eines Felds, schreibt Billings den Platzhalter in den Vorgabetexten der Einstellungen, in Rechnungsentwürfen und in Angeboten (Entwurf oder offen) um. Gestellte Rechnungen und angenommene Angebote bleiben unverändert.

## Werte erfassen und einfrieren

- **Angebote:** Werte lassen sich ändern, solange das Angebot Entwurf oder offen ist. Mit der Annahme werden sie eingefroren, ebenso Einleitungs- und Schlusstext mit aufgelösten Platzhaltern.
- **Rechnungen:** Werte lassen sich nur im Entwurf ändern. Mit dem Stellen werden sie eingefroren.
- **Firmen und Kontakte:** Formulare, Listen und Filter zeigen die Felder des jeweiligen Modells. Ein Pflichtfeld der Firma greift bei Kontakten nicht. Änderungen an eigenen Feldern stehen im Änderungsprotokoll ([crm.md](crm.md#änderungsprotokoll)).
- **Pflichtfelder:** Speichern geht auch mit leerem Pflichtfeld. Ein fehlendes Pflichtfeld verhindert aber das Stellen der Rechnung sowie das Abschließen und die Annahme des Angebots; das Feld wird dann im Formular markiert.
- Ein **Storno** übernimmt die eingefrorenen Werte der Rechnung. **Duplizieren** übernimmt die aktuellen Werte. Aus einem Angebot abgeleitete Entwürfe (z. B. Rechnung aus Auftragsbestätigung) starten leer.
- Gestellte Rechnungen, angenommene Angebote und Auftragsbestätigungen ändern sich nie. Ihre Vorschau liest nur den Snapshot: Umbenennen, Archivieren oder Löschen eines Felds ändert sie nicht. Ältere Dokumente ohne eigene Felder bleiben unverändert lesbar.

## Listen: Spalten und Filter

In den Listen von Firmen, Kontakten, Produkten, Projekten, Angeboten, Rechnungen und Aktivitäten wählst du über **Spalten** die eigenen Felder, die als Spalten erscheinen. Die Spalte lässt sich sortieren. Spaltenwahl und Sortierung merkt sich Billings je Liste.

Mit **Filter** begrenzt du die Liste. Je nach Feldtyp gibt es „enthält“, einen Bereich „von“ und „bis“, Ja/Nein, „ist eine von“ (Auswahl), „ist“ (Verknüpfung) sowie immer „ist leer“ und „ist nicht leer“. Mehrere Filter gelten zusammen und erscheinen als Chips unter „Aktive Filter“. Der Textfilter „enthält“ ignoriert Groß- und Kleinschreibung, auch bei Umlauten, und behandelt ß wie ss. Filter gelten nur, solange die Liste geöffnet ist. Bei Firmen und Kontakten kommen Filter nach Status und Tags dazu, und alle Filter lassen sich mit Spalten und Sortierung als benannte Ansicht speichern ([crm.md](crm.md#listen-status-tags-und-gespeicherte-ansichten)).

## Archivieren, wiederherstellen, löschen

- **Archivieren:** Das Feld verschwindet aus Formularen, Listen und Filtern. Die Werte bleiben erhalten. Vor dem Archivieren nennt Billings, wo das Feld verwendet wird (Datensätze, Vorlagen, Entwürfe, Listenansichten inklusive gespeicherter Ansichten). Unter „Archivierte Felder“ geht es mit **Wiederherstellen** zurück.
- **Endgültig löschen…:** Nur für archivierte Felder. Die Werte werden gelöscht. Vorher legt Billings eine Sicherung unter `backups/vor-feldaenderung-<Datum>-<Uhrzeit>.sqlite3` im Datenordner an; der Name steht im Verlauf. Das Löschen lässt sich nicht zurücknehmen.
- **Typ ändern…:** Im Dialog „Feld bearbeiten“. Billings zeigt vorab, wie viele Werte sich nicht umwandeln lassen; diese werden geleert. Vor der Änderung wird eine Sicherung angelegt, die Typänderung lässt sich nicht zurücknehmen.
- Die Sicherungen `vor-feldaenderung-*` bleiben dauerhaft liegen; Billings löscht oder rotiert sie nicht. Nicht mehr benötigte Sicherungen entfernst du selbst aus dem Ordner `backups`.

## Verlauf

Jede Änderung am Datenmodell steht unter **Verlauf** mit Zeitpunkt, Modell und Beschreibung, bei Sicherungen auch mit deren Dateinamen. **Zurücknehmen** gibt es nur für die jeweils neueste Änderung eines Felds und nicht für Typänderungen und endgültiges Löschen. Einträge einer neueren Billings-Version, die diese Version nicht kennt, werden ausgeblendet; ältere Änderungen lassen sich dann nicht mehr zurücknehmen.

## Beschädigte Felder

Fehlt die Spalte eines Felds in der Datenbank (etwa nach dem Einspielen eines fremden Stands), zeigt Billings das Feld als „Beschädigt“: Es ist in Formularen und Listen ausgeblendet und lässt sich nicht ändern. Mit **Endgültig löschen…** entfernst du es; dabei werden nur die Metadaten gelöscht. Felder, deren Typ diese Version nicht kennt, erscheinen als „Nicht unterstützt“ und werden nur angezeigt.

## Grenzen

- **Keine E-Rechnungs-Abbildung:** Eigene Felder erscheinen auf dem PDF, aber nicht in ZUGFeRD oder XRechnung.
- **Artikelfelder nicht auf Dokumenten:** Für Artikel gibt es „Auf Dokumenten zeigen“ nicht, und `{artikel.…}` ist nicht verfügbar.
- Höchstens 100 Felder je Modell.
- **Migration 011:** Bestehende Felder des früheren Modells „Kunde“ gelten danach für Firmen. Hat ein bisheriger Privatkunde (jetzt Privatkontakt) in einem Feld einen Wert, galt das Feld für beide Arten, damit kein Wert verloren geht; Migration 012 trennt solche Felder (nächster Abschnitt). Neu angelegte Ansprechpartner starten ohne eigene Werte; Pflichtfelder greifen bei ihnen erst beim nächsten Speichern. Siehe [contacts.md](contacts.md#migration-011-bestehende-daten).
- Der Abgleich mit dem Adressbuch ([docs/contacts.md](contacts.md)) lässt eigene Werte unberührt; sie werden nie ins Adressbuch geschrieben.

## Migration 012: getrennte Modelle

Bis Migration 012 gab es ein Modell „Firma / Kontakt“ mit „Gilt für“ (Firmen, Kontakte oder beide). Migration 012 macht daraus die Modelle **Firma** und **Kontakt**, „Gilt für“ entfällt:

1. Felder „nur Firmen“ bleiben Firmenfelder, Felder „nur Kontakte“ werden Kontaktfelder.
2. Ein Feld für „Firmen und Kontakte“ wird Firmenfeld. Für Kontakte entsteht ein neues Feld mit gleicher Beschriftung, gleichem Schlüssel, Typ, Optionen, Pflicht, Reihenfolge, „Auf Dokumenten zeigen“ und Archivstatus, aber neuer ID und eigener Spalte. Die Werte aller Kontakte (auch Ansprechpartner) ziehen in die neue Spalte um und werden in der alten geleert. Es geht kein Wert verloren.
3. Weil beide Felder denselben Schlüssel behalten, lösen `{kunde.<schlüssel>}` und `{ansprechpartner.<schlüssel>}` genauso auf wie vorher.
4. Die Listenansicht der Kontakte zeigt (Spalten und Sortierung) auf das neue Kontaktfeld. Im Verlauf steht das neue Feld als „angelegt (Trennung)“.

Ändert man danach den Schlüssel nur eines der beiden Felder, schreibt Billings die Platzhalter in Vorlagen und Entwürfen um; das andere Feld hört dann nicht mehr auf den alten Schlüssel. Ändere in dem Fall beide.
