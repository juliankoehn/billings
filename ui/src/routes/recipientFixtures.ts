import { emptyCustomer } from "../lib/people"
import { seedOffers } from "./offerFixtures"

/** ACME mit Max, Andere AG mit Lena, Erika als Privatkontakt. */
export async function seedPeople() {
  const { api, acme } = await seedOffers()
  const andere = (await api.customersList()).find((c) => c.companyName === "Andere AG")!
  const max = await api.customersCreate({ ...emptyCustomer("person", acme.id), firstName: "Max", lastName: "Mustermann", email: "max@acme.de" })
  const lena = await api.customersCreate({ ...emptyCustomer("person", andere.id), firstName: "Lena", lastName: "Lange" })
  const erika = await api.customersCreate({
    ...emptyCustomer("person"), firstName: "Erika", lastName: "Muster", street: "Weg 1", postalCode: "12345", city: "Berlin",
  })
  return { api, acme, andere, max, lena, erika }
}
