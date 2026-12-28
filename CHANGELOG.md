# Changelog

## [0.1.19](https://github.com/juliankoehn/billings/compare/v0.1.18...v0.1.19) (2026-12-28)


### Features

* **ui:** Positionen mehrzeilig, Entwurf oben rechts löschen ([b044be7](https://github.com/juliankoehn/billings/commit/b044be756184e099cd78d86e4e29c852ffd8acb9))


### Bug Fixes

* **contacts:** Platzhalter zeigen keine Angaben einer anderen Firma ([328166c](https://github.com/juliankoehn/billings/commit/328166c70f9f52f7cc942fc7cd8ba1f43673a6fa))

## [0.1.18](https://github.com/juliankoehn/billings/compare/v0.1.17...v0.1.18) (2026-12-28)


### Features

* **contacts:** Kontakte mehreren Firmen zuordnen ([d7007fa](https://github.com/juliankoehn/billings/commit/d7007fa5268b7e953230196d52d64ddb646ea57e))


### Bug Fixes

* **contacts:** E-Mail je Firma beim Wechsel der Hauptfirma erhalten ([85ba830](https://github.com/juliankoehn/billings/commit/85ba830f9f7db3388c78a4e2601d394d10f1b822))

## [0.1.17](https://github.com/juliankoehn/billings/compare/v0.1.16...v0.1.17) (2026-12-23)


### Features

* **projects:** Projekt mit seinen Angeboten zu anderem Empfänger verschieben ([#55](https://github.com/juliankoehn/billings/issues/55)) ([e769d7d](https://github.com/juliankoehn/billings/commit/e769d7d166d2922e66d194fe54d0f67973a35bb8))

## [0.1.16](https://github.com/juliankoehn/billings/compare/v0.1.15...v0.1.16) (2026-12-23)


### Bug Fixes

* **ui:** abgeschlossenes Projekt im Angebot weiter anzeigen ([#54](https://github.com/juliankoehn/billings/issues/54)) ([9e9dbca](https://github.com/juliankoehn/billings/commit/9e9dbcad2060f5dc3bdbb339cefa1373d4a3f6d2))

## [0.1.15](https://github.com/juliankoehn/billings/compare/v0.1.14...v0.1.15) (2026-12-23)


### Features

* wiederkehrende Rechnungen, Projektfilter, Angebotskonto und Projekt aus Angebot ([#52](https://github.com/juliankoehn/billings/issues/52)) ([51afd1f](https://github.com/juliankoehn/billings/commit/51afd1fcdce91672b2b37dcf7826dd41964759f4))

## [0.1.14](https://github.com/juliankoehn/billings/compare/v0.1.13...v0.1.14) (2026-12-22)


### Tests

* **mail:** guard the invoice mail button against double clicks ([#50](https://github.com/juliankoehn/billings/issues/50)) ([f854932](https://github.com/juliankoehn/billings/commit/f854932a0259cfcb51a16c7d6fe919218c494e9b))

## [0.1.13](https://github.com/juliankoehn/billings/compare/v0.1.12...v0.1.13) (2026-12-22)


### Features

* **mail:** send offers by mail ([#48](https://github.com/juliankoehn/billings/issues/48)) ([e8b6258](https://github.com/juliankoehn/billings/commit/e8b62584103814444f8945b66f51f45d2dca2e2b))

## [0.1.12](https://github.com/juliankoehn/billings/compare/v0.1.11...v0.1.12) (2026-12-22)


### Features

* **mail:** Rechnung per Mail senden ([6c6440e](https://github.com/juliankoehn/billings/commit/6c6440eddac1fe3b52b31405ad69036bc707ae71))

## [0.1.11](https://github.com/juliankoehn/billings/compare/v0.1.10...v0.1.11) (2026-12-22)


### Features

* **time:** booking types day, quantity and flat rate besides hours ([#40](https://github.com/juliankoehn/billings/issues/40)) ([dae4273](https://github.com/juliankoehn/billings/commit/dae42739e97d44a53869694a81b037edc9753817))

## [0.1.10](https://github.com/juliankoehn/billings/compare/v0.1.9...v0.1.10) (2026-12-18)


### Features

* hide vat id, leitweg id, e-invoice format and reverse charge for private contacts ([775a2ce](https://github.com/juliankoehn/billings/commit/775a2ceaa809e30a8f94d57fca669359d5922734))
* **ui:** company combobox with create, contact adder on company page, lock outside press while dirty ([71f0c4b](https://github.com/juliankoehn/billings/commit/71f0c4becc7c5fcdf43ed4ff69832ccba2a70f33))

## [0.1.9](https://github.com/juliankoehn/billings/compare/v0.1.8...v0.1.9) (2026-12-18)


### Features

* **contacts:** map address book cards to people and companies ([544eb1a](https://github.com/juliankoehn/billings/commit/544eb1ad66844dfea65d61c9bd033b15e389a30c))
* **core:** activities replace notes ([981ece7](https://github.com/juliankoehn/billings/commit/981ece7acc78225e6a7ead354dd975ada79232be))
* **core:** archive, delete, type change and undo for custom fields ([d004bd9](https://github.com/juliankoehn/billings/commit/d004bd9407ebaa21b8d7cb18d0958f656a4d668b))
* **core:** companies and contacts data model ([bb6ca74](https://github.com/juliankoehn/billings/commit/bb6ca743e24c8bf2677eb331f9d3782e635784c7))
* **core:** company address optional until a document leaves ([552dd8e](https://github.com/juliankoehn/billings/commit/552dd8e30f5cc221771cb8757050968a0d9bbb4c))
* **core:** crm statuses, tags, change log and split data models ([d0fe53a](https://github.com/juliankoehn/billings/commit/d0fe53a0dddd132487fb16584b78c6835b525572))
* **core:** custom field definitions with runtime columns and revisions ([224823f](https://github.com/juliankoehn/billings/commit/224823fbddccbe1c023e4bc481e441ba80c8e231))
* **core:** custom fields on invoices, frozen at issue ([593c681](https://github.com/juliankoehn/billings/commit/593c6817146a013153f8254d7f152981165541e5))
* **core:** custom fields on offers and order confirmations ([d23967d](https://github.com/juliankoehn/billings/commit/d23967dd3fd25898f3437bde24c5fc1cd1ec220d))
* **core:** notes, timeline, project contacts and saved views ([850c4fb](https://github.com/juliankoehn/billings/commit/850c4fbf8c5eb9794f068bd639bee3b3e672e56b))
* **core:** read, validate and write custom values for customers, articles, projects ([1425c48](https://github.com/juliankoehn/billings/commit/1425c4835ada7d7e01f0d8907c331ee977290962))
* **core:** recipients and contact persons on documents ([5725320](https://github.com/juliankoehn/billings/commit/57253204b40e25a6804ca57a970e52f319f6f677))
* **core:** report bookings, totals and groups ([5f36278](https://github.com/juliankoehn/billings/commit/5f3627878b54608af9ea2fb2647c41de73ec4774))
* **core:** report csv and json export ([2adc52d](https://github.com/juliankoehn/billings/commit/2adc52d79515e49d080796237bb2bc761d08ba70))
* **core:** resolve custom field placeholders in document texts ([5a0aac8](https://github.com/juliankoehn/billings/commit/5a0aac886c0976326dc5582d40d77910463b6408))
* **core:** schema check, filters and list views for custom fields ([0da8d91](https://github.com/juliankoehn/billings/commit/0da8d91e679218c8a1e66c246478d4c9c4923de6))
* **core:** system field metadata for the data model ([60fd4ab](https://github.com/juliankoehn/billings/commit/60fd4ab13baae34d493f9825766376c5d5ddc70f))
* custom fields, companies & contacts, mini CRM ([a58ebe4](https://github.com/juliankoehn/billings/commit/a58ebe46bd54b41969ac62a088fea2bbd8f86810))
* **desktop:** activity commands and notifications ([b400772](https://github.com/juliankoehn/billings/commit/b4007721b9e5ab35159aaf43b07b51ec84347a3d))
* **desktop:** companies and contacts commands ([d69ec8c](https://github.com/juliankoehn/billings/commit/d69ec8c5582083688dbf26ca8de9c5ce1872a26d))
* **desktop:** crm commands ([19aaac1](https://github.com/juliankoehn/billings/commit/19aaac18038fe14477acfd3953311d83c3355333))
* **desktop:** custom field commands ([550f3c8](https://github.com/juliankoehn/billings/commit/550f3c8346df252572f0a01cf993089f6ad8bec8))
* **desktop:** report commands ([d705aab](https://github.com/juliankoehn/billings/commit/d705aab5614fed4791d3b82d2ad7b3a1cf3623f7))
* **pdf:** printable report ([c968186](https://github.com/juliankoehn/billings/commit/c968186eb0673b6fb3eee14363a3237dd97bd0db))
* **ui:** activities list, dialog and reminders ([ff1efd7](https://github.com/juliankoehn/billings/commit/ff1efd703cbbd6530b1e62d4e74a8df06a2df5eb))
* **ui:** activity api client, fakes and activities placeholder route ([c5b5b9d](https://github.com/juliankoehn/billings/commit/c5b5b9d9f88a4750d111e2a38347747aaf44232a))
* **ui:** activity types settings ([80db909](https://github.com/juliankoehn/billings/commit/80db909ec45b4426014498756ef1d1d325786d57))
* **ui:** companies and contacts pages ([bf75142](https://github.com/juliankoehn/billings/commit/bf75142d0ddbbaabfae3ae362e781d10c9cd682d))
* **ui:** crm detail pages, timeline and notes ([8a20323](https://github.com/juliankoehn/billings/commit/8a20323ca655c155a53ff45524f62c39df02d801))
* **ui:** crm list filters, saved views and project contacts ([126cb3d](https://github.com/juliankoehn/billings/commit/126cb3d082932ccbb51d5e43b76eeade196abe17))
* **ui:** custom field API and fake ([a25aaec](https://github.com/juliankoehn/billings/commit/a25aaec3f734f34fdb2fd3f27ec06a1c91d0a809))
* **ui:** custom field columns and filters in lists ([c802f1f](https://github.com/juliankoehn/billings/commit/c802f1f94f91cfcca900a16ea9b891cade6b3a02))
* **ui:** custom fields in forms and placeholder menu ([75ae2eb](https://github.com/juliankoehn/billings/commit/75ae2eb3201ecf486b64c7ebdb693c45ca052a4b))
* **ui:** data model settings ([e18c925](https://github.com/juliankoehn/billings/commit/e18c925eac22b0e0d19c78c6a34fdbf2092c5e81))
* **ui:** group companies and contacts in a CRM menu ([3782a45](https://github.com/juliankoehn/billings/commit/3782a45b3cfc143ade4ab7c3f957cdb5f27f7a8c))
* **ui:** pipedrive-style company and contact pages ([0760fc1](https://github.com/juliankoehn/billings/commit/0760fc1208c2b8b7d2c90d5dc95e74cd20dac660))
* **ui:** recipient picker and contact person on documents ([34fdd6e](https://github.com/juliankoehn/billings/commit/34fdd6e3f8a1e604294f1b9305285bb82ab3f916))
* **ui:** report page ([3c0e061](https://github.com/juliankoehn/billings/commit/3c0e061c249855b356f63889ea8903dcb26d0640))
* **ui:** settings side navigation and data model pages ([cbd4f7d](https://github.com/juliankoehn/billings/commit/cbd4f7ddcd9f0b6d9b6129c156f4d4823ec57417))
* **ui:** split data models, status and tag settings ([1de8c8e](https://github.com/juliankoehn/billings/commit/1de8c8ef9e30c9d73d256e7dde8d58dcbe34580c))


### Bug Fixes

* **core:** activities review findings ([9ee8860](https://github.com/juliankoehn/billings/commit/9ee8860efcb68b77e3cdbf747163216ddcf40398))
* **core:** crm review findings ([8d51a09](https://github.com/juliankoehn/billings/commit/8d51a09a3ca1cec811d6b691130a7f91f800c269))
* **core:** derive required system fields from validation and export them as JSON ([b8f3290](https://github.com/juliankoehn/billings/commit/b8f3290b5ea5aa730148f5e43df383072f8abe81))
* **core:** do not re-check unchanged link targets when saving custom values ([0b50b65](https://github.com/juliankoehn/billings/commit/0b50b65343813348f41d86cd53ad6cc77b10d0c4))
* **core:** fold Unicode case and sharp s in custom field contains filter ([c6d7938](https://github.com/juliankoehn/billings/commit/c6d79382b7ef1f49520ae1dd5268416a81721e18))
* **core:** freeze resolved offer texts at accept, check fields on accept, rewrite open offers ([3fa6d7a](https://github.com/juliankoehn/billings/commit/3fa6d7a2535f6e987bc7e960390c61d87224eeff))
* **core:** harden custom field metadata loading; docs ([b211841](https://github.com/juliankoehn/billings/commit/b211841654cc63be313216493622cfa998959168))
* **core:** ignore CRLF when checking systemFields.json ([3709087](https://github.com/juliankoehn/billings/commit/3709087260a25f437ae0d14315bd6475710f1cc6))
* **core:** open offers keep editable custom values ([7d1dab0](https://github.com/juliankoehn/billings/commit/7d1dab068bb6a5d81582cbd0904198f9277ce72a))
* **core:** recipient and contact person consistency for companies and contacts ([8ea7d7f](https://github.com/juliankoehn/billings/commit/8ea7d7f83a32040e7acbb48c780b4244bd2678f5))
* **core:** refuse type change to select when no option can be derived ([d2f47c2](https://github.com/juliankoehn/billings/commit/d2f47c20a9d793f8afc037839c8f780128b01e4d))
* report custom range guard, csv formula cells and precise unit price ([ae9744a](https://github.com/juliankoehn/billings/commit/ae9744ad98d1ddbcd3a9bb6437dcea025247f044))
* **ui:** activities review findings ([60d3b6d](https://github.com/juliankoehn/billings/commit/60d3b6d9671f087ff66ab339fb6157a94e8bc2a7))
* **ui:** animate only the content when switching settings pages ([8973704](https://github.com/juliankoehn/billings/commit/8973704ff6377857f2af652055c17d681f3b42a9))
* **ui:** crm review findings ([6bda4e8](https://github.com/juliankoehn/billings/commit/6bda4e869d8512d9a813e30d6a5c4f468b8508d4))
* **ui:** ignore aborted view transitions ([067bbfd](https://github.com/juliankoehn/billings/commit/067bbfda0f58a78a4748885afbf5135cdfd34383))
* **ui:** keep rewritten placeholder keys in settings default texts ([906f8c9](https://github.com/juliankoehn/billings/commit/906f8c97f5073cab607ebb841c398cda571f382a))
* **ui:** required yes/no fields can be saved as no ([d57d748](https://github.com/juliankoehn/billings/commit/d57d74873fc8c37d0baf74794d1a3f56ae4aae4b))
* **ui:** settings data model review findings ([5be6137](https://github.com/juliankoehn/billings/commit/5be613704cca09ead817af7df314fa42e7daf225))
* **ui:** settings switch without size morph or scroll jump ([b268eac](https://github.com/juliankoehn/billings/commit/b268eac351691dcf65cccd63369dfb5ffe5d7e65))
* **ui:** use derived isCompany from core in contact picker ([c8816b3](https://github.com/juliankoehn/billings/commit/c8816b394f9811387a0a50a6ec0c32cb50a666a0))


### Performance Improvements

* **contacts:** count source links in core instead of per customer ([#30](https://github.com/juliankoehn/billings/issues/30)) ([1538000](https://github.com/juliankoehn/billings/commit/153800019e7a272b51d7167e093b5f0f1829511a))

## [0.1.8](https://github.com/juliankoehn/billings/compare/v0.1.7...v0.1.8) (2026-12-16)


### Features

* **contacts:** iCloud and CardDAV contact source ([#29](https://github.com/juliankoehn/billings/issues/29)) ([24c946a](https://github.com/juliankoehn/billings/commit/24c946a93febd2a0c0f101a160fc18de2a95f3e5))
* **core:** contact source interface and in-memory adapter ([eae907f](https://github.com/juliankoehn/billings/commit/eae907f64c79c1fdf85ca30e158fbf5eac1568fa))
* **core:** contact_links table and machine id ([0a81adc](https://github.com/juliankoehn/billings/commit/0a81adcbdc76f31947e98fb40e6c07d513b977b9))
* **core:** create, link, lock customers and reconcile contact changes ([93c7fd4](https://github.com/juliankoehn/billings/commit/93c7fd444aca450c34b84510eff0a6ee043d1cbf))
* **desktop:** contact commands and registry ([2bee929](https://github.com/juliankoehn/billings/commit/2bee92939c0e12e7324a05e2e39111d773fb397d))
* **desktop:** macOS contacts adapter ([4ef7016](https://github.com/juliankoehn/billings/commit/4ef70160de7c2145a6e97b84a02333c11fc9ab6b))
* **ui:** contacts api layer and fake ([a679801](https://github.com/juliankoehn/billings/commit/a6798011fa169af70d9522008e42c017362b1284))
* **ui:** contacts picker, locked fields and change dialog ([3f67e1f](https://github.com/juliankoehn/billings/commit/3f67e1f91813d8533306fa85812172c49179f9a1))


### Bug Fixes

* **contacts:** address review findings ([2d031e8](https://github.com/juliankoehn/billings/commit/2d031e8a2b9507d53cb927efd0867d67841c6ee9))
* **deps:** adapt to hayro 0.10 and align @ui-sdk/core with svelte beta.25 ([8fa5dc9](https://github.com/juliankoehn/billings/commit/8fa5dc9321aebc18a0335c98437281e736b0d7d8))

## [0.1.7](https://github.com/juliankoehn/billings/compare/v0.1.6...v0.1.7) (2026-12-03)


### Features

* **core:** metrics count final invoices by their remainder ([5dfc7de](https://github.com/juliankoehn/billings/commit/5dfc7dee74196df0f7b873bc521c6949146b13d0))
* **desktop:** installment commands ([278432a](https://github.com/juliankoehn/billings/commit/278432a4caad2ec1d2de405820374a812c22702b))
* **einvoice:** installment and final invoices ([8519c87](https://github.com/juliankoehn/billings/commit/8519c87119a54ef3ab65c64e090de691eda75377))
* **pdf:** installment and final invoice layout ([5caab70](https://github.com/juliankoehn/billings/commit/5caab700327f28f2a364d09372e5fbef99e6357a))
* **ui:** installments and final invoices ([f879ce4](https://github.com/juliankoehn/billings/commit/f879ce4a76a3ad5c8113b2ef8ce3421218c15eff))
* **ui:** Vorgänge als Dropdown mit Rechnungen und Angebote in der Navigation ([de843e8](https://github.com/juliankoehn/billings/commit/de843e847b3137f1bf105edb520f8e491d9349f8))


### Bug Fixes

* installment review findings ([a881c46](https://github.com/juliankoehn/billings/commit/a881c46fa54e61ff61379c3de428283459a4ecc4))
* **pdf:** list deduction tax per rate on its own line ([82e56cc](https://github.com/juliankoehn/billings/commit/82e56cc6561136f79b4736796785d06c94f9cd66))
* **ui:** tidy payment plan and installment dialog inputs ([2fe9f8b](https://github.com/juliankoehn/billings/commit/2fe9f8b7600b8ff053d6448d5efaa5118a07ed48))

## [0.1.6](https://github.com/juliankoehn/billings/compare/v0.1.5...v0.1.6) (2026-12-02)


### Features

* **core:** bill offers by positions ([a53cfe8](https://github.com/juliankoehn/billings/commit/a53cfe806c84d3e846abd3d9ad672c08ba17f3c7))
* **core:** create an invoice from an accepted offer ([0645402](https://github.com/juliankoehn/billings/commit/0645402563057e2b45060697a25687bb52423a6d))
* **core:** invoice lines remember their offer line ([1fb7ff4](https://github.com/juliankoehn/billings/commit/1fb7ff49ba113bc2780a1b83773128e64bf59699))
* **core:** offer and order confirmation PDFs from the invoice template ([cce83dd](https://github.com/juliankoehn/billings/commit/cce83dda9d39be9773c3fdd971b1e9a40b350ff9))
* **core:** offer billing progress per position ([4b6f3a8](https://github.com/juliankoehn/billings/commit/4b6f3a8680169342691c767d90e9bec666487ba2))
* **core:** offer drafts with line kinds and optional items ([8a769de](https://github.com/juliankoehn/billings/commit/8a769de5e5200cbeeb44f300ceb4c32f55e2a3ed))
* **core:** offer lifecycle with numbers, acceptance and frozen content ([30c8179](https://github.com/juliankoehn/billings/commit/30c8179883ab44ec625a579e7747682fd717bd73))
* **core:** order confirmations with own number range ([0747ea1](https://github.com/juliankoehn/billings/commit/0747ea170d8c4701f236a50016376467c49ebcc4))
* **desktop:** bill offer positions command ([5867263](https://github.com/juliankoehn/billings/commit/58672639b2cdcaff9a77bc43054e2f555ca4552a))
* **desktop:** offer commands and API ([3584194](https://github.com/juliankoehn/billings/commit/3584194dd377e590b749c400881276d2ab7d8b7b))
* **ui:** bill offers by positions ([c220988](https://github.com/juliankoehn/billings/commit/c22098808a30a1fb02f3fe9704b48eb733972012))
* **ui:** offer settings and number ranges ([ff7d1c7](https://github.com/juliankoehn/billings/commit/ff7d1c724c0f41e07113f0ae823d66170d8f9d52))
* **ui:** offers list, editor, acceptance, confirmations ([61b812f](https://github.com/juliankoehn/billings/commit/61b812f646d0449ee6abeee060015b84a47445ee))


### Bug Fixes

* keep duplicated offer invoices linked, align fake storno, reject unparsable quantities ([8c653aa](https://github.com/juliankoehn/billings/commit/8c653aa876449d0ad71b45051b8c7500ce561c9f))
* offer review findings ([75386ff](https://github.com/juliankoehn/billings/commit/75386ff9c80c459ac952816472fac8e2c04a613d))

## [0.1.5](https://github.com/juliankoehn/billings/compare/v0.1.4...v0.1.5) (2026-12-02)


### Features

* **core:** assign invoices to projects, also after issuing ([c5d1ed0](https://github.com/juliankoehn/billings/commit/c5d1ed01bb62a731200fb6e20ad71dedcf51c7d9))
* **core:** bill recorded time as invoice lines ([9ab8e13](https://github.com/juliankoehn/billings/commit/9ab8e13c147ec2750171da899a177ce54e4562d2))
* **core:** optional time report page on invoices ([5c5c9e9](https://github.com/juliankoehn/billings/commit/5c5c9e9591601ee05428070190f4cf74a7ce9b70))
* **core:** project budget and hours statistics ([76592f9](https://github.com/juliankoehn/billings/commit/76592f9c4144fda8ae77f9dcfa1845dc6b260c3e))
* **core:** project on invoice PDF and in e-invoice (BT-11) ([e9a90d6](https://github.com/juliankoehn/billings/commit/e9a90d6dbbdc123e9c2564c4ccf00a25d8f3418a))
* **core:** projects with budget, rates from catalog and billing increment ([30c0365](https://github.com/juliankoehn/billings/commit/30c03655d5385f1e4ed56968cf4801203cfe9744))
* **core:** time entries and persistent timer ([0e7a686](https://github.com/juliankoehn/billings/commit/0e7a68639a9fdb922640121d76ab9336975baa56))
* **desktop:** project commands and API ([cd03b7f](https://github.com/juliankoehn/billings/commit/cd03b7f81cd4f97d32e7863190804aa3b76ad09a))
* **desktop:** time tracking commands and API ([12652bc](https://github.com/juliankoehn/billings/commit/12652bcc8ed247a84b5a85ff4d90bca8c24e2d87))
* number range for projects and a settings tab for all number ranges ([e4fbe64](https://github.com/juliankoehn/billings/commit/e4fbe6409d18cc2f0023090ee48dc7a7b8777abf))
* **ui:** assign issued invoices to projects in the invoice view and flag capped timers ([494c49c](https://github.com/juliankoehn/billings/commit/494c49cc4bab43892da9eb25d439502768c9d5e6))
* **ui:** projects list, project page, assignment and customer project cards ([1f46919](https://github.com/juliankoehn/billings/commit/1f46919bc738bbe03ce5513f26fd86158b2d76ab))
* **ui:** time tracking, timer and billing hours ([782796d](https://github.com/juliankoehn/billings/commit/782796d737421148e83b20e514d4358ca460e8fb))


### Bug Fixes

* **core:** keep billed time consistent when reassigning, closing or editing projects ([54a25ef](https://github.com/juliankoehn/billings/commit/54a25ef1454d2dfdabdea8976d8df76a2b95a3a7))
* freeze billing step per invoice and reject stale draft saves ([8fabb1b](https://github.com/juliankoehn/billings/commit/8fabb1b3b6466d701f7f228a3893b5369e096edb))

## [0.1.4](https://github.com/juliankoehn/billings/compare/v0.1.3...v0.1.4) (2026-12-01)


### Features

* **desktop:** draw a rounded window frame on Linux ([429d0c6](https://github.com/juliankoehn/billings/commit/429d0c6fab7795490e1bc38c68f3ef68021dee2e))
* **ui:** show installed version in settings info tab ([83d2165](https://github.com/juliankoehn/billings/commit/83d2165190a614b42d008b423ac2c3b0972377a8))
* **ui:** show update progress and block closing during install ([091012f](https://github.com/juliankoehn/billings/commit/091012fe10fa3e2854b8752c2772177fe6caa839))


### Bug Fixes

* **ci:** verify AppImage tools and the built AppImage ([6e47bef](https://github.com/juliankoehn/billings/commit/6e47bef1351d206c41214d45f2e9978af909e813))

## [0.1.3](https://github.com/juliankoehn/billings/compare/v0.1.2...v0.1.3) (2026-12-01)


### Features

* **core:** design preview with sample invoice ([d0c11d3](https://github.com/juliankoehn/billings/commit/d0c11d343ee9e78253ea9a44bcf716915be2f616))
* **core:** freeze design and letterhead in issued invoices ([f67749b](https://github.com/juliankoehn/billings/commit/f67749b429574eb883d6216130a213649d43b82d))
* **core:** invoice design model and validation ([d3010b3](https://github.com/juliankoehn/billings/commit/d3010b3222ae0d260183c7d98e913064c097d8d5))
* **core:** letterhead upload with PDF/A-safe conversion ([efcc085](https://github.com/juliankoehn/billings/commit/efcc085ada4da5912f0f00d3fb831cd4e9da1382))
* expose design commands ([e684e9d](https://github.com/juliankoehn/billings/commit/e684e9d00e382e6f73011836b38781c9303edcae))
* **pdf:** four invoice layouts with fonts, colors and table styles ([c3bfc19](https://github.com/juliankoehn/billings/commit/c3bfc19f2578076ca2453766bd6b42b0fbcff960))
* **ui:** design tab with templates, controls and live preview ([cf274f7](https://github.com/juliankoehn/billings/commit/cf274f7a15f7f05c13ff456eaba9180d4b036647))


### Bug Fixes

* keep legacy layout for default design, protect letterhead from stale saves, harden uploads ([ea6a38d](https://github.com/juliankoehn/billings/commit/ea6a38dc6546cafb69a135af90d0a05ae9d16bb0))

## [0.1.2](https://github.com/juliankoehn/billings/compare/v0.1.1...v0.1.2) (2026-12-01)


### Features

* format and check IBAN while typing ([7923b02](https://github.com/juliankoehn/billings/commit/7923b02e93bba401500e06dc8c34cfbd24cc3922))
* save issued PDFs via file dialog (editor and list) ([200c84f](https://github.com/juliankoehn/billings/commit/200c84f27f76100012ede0004e6be52fa074b514))
* yellow app icon matching the Billings brand ([fc35e68](https://github.com/juliankoehn/billings/commit/fc35e68209e6a14bd1e9ddc5474c4eaa8e45119e))

## [0.1.1](https://github.com/juliankoehn/billings/compare/v0.1.0...v0.1.1) (2026-12-01)


### Features

* **core:** articles catalog service and commands ([be84716](https://github.com/juliankoehn/billings/commit/be84716a40b3301df12b414b721c8d6eacaade1b))
* **core:** automatic customer numbers with configurable format ([2d95a67](https://github.com/juliankoehn/billings/commit/2d95a6728a2ee4b9b6fa1c68448b7d70d2a3570c))
* **core:** decimal totals with per-rate tax rounding and EN16931 categories ([f9d2e14](https://github.com/juliankoehn/billings/commit/f9d2e14ba6fd85c848e35310c1b36edb8f3cbf0a))
* **core:** DIN 5008 invoice PDF/A-3b via typst ([9164b10](https://github.com/juliankoehn/billings/commit/9164b1084c832c64e51661280bd49e476a1cdcbb))
* **core:** EN 16931 / XRechnung 3.0 CII generator, validated with KoSIT ([adb3c09](https://github.com/juliankoehn/billings/commit/adb3c09ef67763cc663f3e08f2323eac6fa4f302))
* **core:** invoice drafts and duplication ([0bee1c8](https://github.com/juliankoehn/billings/commit/0bee1c81b32cad08bac2a6199aadb6b87ac28851))
* **core:** invoice number patterns and monthly period shifting ([f683589](https://github.com/juliankoehn/billings/commit/f6835898625385ca45cdcb5b6ca19bbacb0cf20a))
* **core:** issue invoices atomically, paid status and cancellations ([40c657c](https://github.com/juliankoehn/billings/commit/40c657c6be9e54520c31d7e9f39ed529b977e69e))
* **core:** multiple payment methods with GiroCode and PayPal QR on invoices ([4e9eab4](https://github.com/juliankoehn/billings/commit/4e9eab4bee33c48ecafcea4f756ca61b76e1d38c))
* **core:** sqlite store, settings and customers ([c20aec9](https://github.com/juliankoehn/billings/commit/c20aec92fc5ec4935551e561906aded425350624))
* **desktop:** custom title bar in the top band with own window controls ([1ff0ab8](https://github.com/juliankoehn/billings/commit/1ff0ab8068e13c5f6ea60f109ce6d72c6cc56dc3))
* **desktop:** signed self-update via GitHub releases, disabled in containers and Kubernetes ([b1dbbe2](https://github.com/juliankoehn/billings/commit/b1dbbe2f16e303859c4af17db5d6800523852e49))
* **desktop:** tauri commands and daily backups ([ba51e28](https://github.com/juliankoehn/billings/commit/ba51e289613159a1d9cefd4cc128d6e172f5a460))
* E-Rechnung – ZUGFeRD (EN 16931) embedded in PDF/A-3, XRechnung 3.0 per customer, validated in CI with KoSIT and Mustang ([3e0038b](https://github.com/juliankoehn/billings/commit/3e0038bbeef4ffcb3c3fb3e7b9798a7bc0bb0529))
* link invoices and their cancellations, open storno PDF, surface PDF open errors ([ad85f70](https://github.com/juliankoehn/billings/commit/ad85f70928e06cac6c3b735860e60ee21de61b24))
* record payment date when marking invoices as paid ([a8a0e6b](https://github.com/juliankoehn/billings/commit/a8a0e6b3d6e34324ba779d00ec72e3460aa03fe7))
* **ui:** api client, router, layout and german formatting ([bc4de68](https://github.com/juliankoehn/billings/commit/bc4de682cd0ed38be3df5233899b5d5132561dbe))
* **ui:** customers ([166cef4](https://github.com/juliankoehn/billings/commit/166cef404350b71e74af2f09569bad63cba0f76b))
* **ui:** edit tax rates one by one (allows 7,5 %) ([12c1e36](https://github.com/juliankoehn/billings/commit/12c1e36f233b178bbbabdc6cb6a89387a05951ca))
* **ui:** Einschreiben redesign with top nav, dialogs for products and customers, customer dashboard ([80d2ad7](https://github.com/juliankoehn/billings/commit/80d2ad7e5a5583851f40886e2a834cd54a5fe9ca))
* **ui:** invoice list, editor with live preview and issuing ([311f3b3](https://github.com/juliankoehn/billings/commit/311f3b379f2a3ccbd25bd569b8bbeb5f5a29dd77))
* **ui:** motion (dialogs, popups, page transitions), bundled fonts, sample dev data ([8ae2fd2](https://github.com/juliankoehn/billings/commit/8ae2fd250abe345670d8706e270f301c4396a404))
* **ui:** payment methods in settings, per customer and per invoice ([9efa897](https://github.com/juliankoehn/billings/commit/9efa897a3a0ab14b520c477a0f907ed7aa7a18c3))
* **ui:** products catalog and product picker in invoice editor ([22aba4f](https://github.com/juliankoehn/billings/commit/22aba4faecc988dfd49f6eb751bf3c3ef947a3f7))
* **ui:** rename invoices section to Vorgänge, add cancellation filter ([845317a](https://github.com/juliankoehn/billings/commit/845317a59de951719d45b5ba77c68752e8c30bb3))
* **ui:** settings page ([5e42299](https://github.com/juliankoehn/billings/commit/5e4229977add6ac54a7ae3de603043f91aa8c62f))


### Bug Fixes

* **core:** storno minus signs, rate column only for domestic, 0% exemption note, yearly reset by later year only, fsync archived PDF ([b50ada4](https://github.com/juliankoehn/billings/commit/b50ada4b1fb04f77191e5e22268993eb1724c64b))
* remaining review minors (empty price, period check, keyed line nets, preview sequencing, frozen logo, CSP, async commands, deleted customer, storno duplicate), immediate tax rate management with confirmation ([2434866](https://github.com/juliankoehn/billings/commit/24348664581cf4c3980b0610f3543a0c679d464f))
* **ui:** editor layout, dev preview with sample data ([1bc72fb](https://github.com/juliankoehn/billings/commit/1bc72fbe02b72c6331fcd7877e060dfc59ddcf5d))
* **ui:** stop issuing on failed save, flush edits before leaving, storno not counted as open, 0.500 parsing; settings for customer numbers and 0% note; preview without inner scrollbar ([069eca2](https://github.com/juliankoehn/billings/commit/069eca212bbc129148635523181488c9897585c0))
* **ui:** vite client types ([3c3bd20](https://github.com/juliankoehn/billings/commit/3c3bd20090ae65822469049ac7988e7b01312d04))
