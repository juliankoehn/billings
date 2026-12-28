use crate::model::invoice::{InvoiceKind, InvoiceSnapshot, ServiceTime};
use crate::model::settings::PaymentKind;
use crate::tax::{TaxCategory, TaxMode, tax_category};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    En16931,
    XRechnung,
}

impl Profile {
    pub fn guideline(self) -> &'static str {
        match self {
            Profile::En16931 => "urn:cen.eu:en16931:2017",
            Profile::XRechnung => {
                "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0"
            }
        }
    }

    pub fn factur_x_level(self) -> &'static str {
        match self {
            Profile::En16931 => "EN 16931",
            Profile::XRechnung => "XRECHNUNG",
        }
    }
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

fn date(d: NaiveDate) -> String {
    format!(
        r#"<udt:DateTimeString format="102">{}</udt:DateTimeString>"#,
        d.format("%Y%m%d")
    )
}

fn amount(v: Decimal) -> String {
    format!("{:.2}", crate::money::round2(v))
}

fn num(v: Decimal) -> String {
    v.normalize().to_string()
}

fn category_code(c: TaxCategory) -> &'static str {
    match c {
        TaxCategory::S => "S",
        TaxCategory::Z => "Z",
        TaxCategory::AE => "AE",
        TaxCategory::O => "O",
        TaxCategory::E => "E",
    }
}

fn exemption(c: TaxCategory, note: Option<&str>) -> Option<(String, Option<&'static str>)> {
    let text = |fallback: &str| {
        note.filter(|n| !n.trim().is_empty())
            .unwrap_or(fallback)
            .to_string()
    };
    match c {
        TaxCategory::S => None,
        TaxCategory::Z => None,
        TaxCategory::AE => Some((text("Reverse charge"), Some("VATEX-EU-AE"))),
        TaxCategory::O => Some((
            text("Nicht im Inland steuerbare Leistung"),
            Some("VATEX-EU-O"),
        )),
        TaxCategory::E => Some((text("Steuerbefreit nach § 19 UStG"), None)),
    }
}

/// UNTDID 1001 „Partial invoice“ für Abschlagsrechnungen; von KoSIT (XRechnung) und Mustang
/// (ZUGFeRD EN 16931) akzeptiert, siehe `scripts/validate-einvoice.sh`.
const INSTALLMENT_TYPE_CODE: u16 = 326;

/// Builds a UN/CEFACT Cross Industry Invoice (CII, D16B) for EN 16931 or XRechnung 3.0.
/// Cancellations are written as credit notes (381) with positive amounts.
pub fn cii_xml(s: &InvoiceSnapshot, profile: Profile) -> String {
    let credit_note = s.kind == InvoiceKind::Cancellation;
    let sign = |v: Decimal| if credit_note { -v } else { v };
    let mode = s.buyer.tax_mode;
    let not_subject = !s.small_business && mode == TaxMode::ThirdCountry;
    let xr = profile == Profile::XRechnung;

    let mut x = String::new();
    x.push_str(r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    x.push('\n');
    x.push_str(r#"<rsm:CrossIndustryInvoice xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100" xmlns:ram="urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100" xmlns:qdt="urn:un:unece:uncefact:data:standard:QualifiedDataType:100" xmlns:udt="urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100">"#);

    x.push_str("<rsm:ExchangedDocumentContext>");
    x.push_str("<ram:BusinessProcessSpecifiedDocumentContextParameter><ram:ID>urn:fdc:peppol.eu:2017:poacc:billing:01:1.0</ram:ID></ram:BusinessProcessSpecifiedDocumentContextParameter>");
    let _ = write!(
        x,
        "<ram:GuidelineSpecifiedDocumentContextParameter><ram:ID>{}</ram:ID></ram:GuidelineSpecifiedDocumentContextParameter>",
        profile.guideline()
    );
    x.push_str("</rsm:ExchangedDocumentContext>");

    x.push_str("<rsm:ExchangedDocument>");
    let _ = write!(x, "<ram:ID>{}</ram:ID>", esc(&s.number));
    let _ = write!(
        x,
        "<ram:TypeCode>{}</ram:TypeCode>",
        match s.kind {
            InvoiceKind::Cancellation => 381,
            InvoiceKind::Installment => INSTALLMENT_TYPE_CODE,
            InvoiceKind::Invoice | InvoiceKind::Final => 380,
        }
    );
    let _ = write!(
        x,
        "<ram:IssueDateTime>{}</ram:IssueDateTime>",
        date(s.invoice_date)
    );
    let deductions_note = if s.deductions.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = s
            .deductions
            .iter()
            .map(|d| {
                format!(
                    "{} vom {} ({} EUR brutto)",
                    d.number,
                    d.invoice_date.format("%d.%m.%Y"),
                    amount(sign(d.gross))
                )
            })
            .collect();
        format!("Abzüglich Abschläge: {}", list.join(", "))
    };
    for note in [&s.intro_text, &s.closing_text, &deductions_note] {
        if !note.trim().is_empty() {
            let _ = write!(
                x,
                "<ram:IncludedNote><ram:Content>{}</ram:Content></ram:IncludedNote>",
                esc(note.trim())
            );
        }
    }
    x.push_str("</rsm:ExchangedDocument>");

    x.push_str("<rsm:SupplyChainTradeTransaction>");
    for (i, l) in s.lines.iter().enumerate() {
        let cat = tax_category(l.tax_rate, mode, s.small_business);
        let rate = crate::tax::effective_rate(l.tax_rate, mode, s.small_business);
        let net = s.totals.line_nets.get(i).copied().unwrap_or(l.net);
        x.push_str("<ram:IncludedSupplyChainTradeLineItem>");
        let _ = write!(
            x,
            "<ram:AssociatedDocumentLineDocument><ram:LineID>{}</ram:LineID></ram:AssociatedDocumentLineDocument>",
            l.position
        );
        x.push_str("<ram:SpecifiedTradeProduct>");
        // BT-153 ist ein Name: Umbrüche aus der Bezeichnung werden zu Leerzeichen.
        let name = l.title.lines().collect::<Vec<_>>().join(" ");
        let _ = write!(x, "<ram:Name>{}</ram:Name>", esc(&name));
        if !l.description.trim().is_empty() {
            let _ = write!(
                x,
                "<ram:Description>{}</ram:Description>",
                esc(l.description.trim())
            );
        }
        x.push_str("</ram:SpecifiedTradeProduct>");
        let _ = write!(
            x,
            "<ram:SpecifiedLineTradeAgreement><ram:NetPriceProductTradePrice><ram:ChargeAmount>{}</ram:ChargeAmount></ram:NetPriceProductTradePrice></ram:SpecifiedLineTradeAgreement>",
            num(l.unit_price)
        );
        let _ = write!(
            x,
            r#"<ram:SpecifiedLineTradeDelivery><ram:BilledQuantity unitCode="{}">{}</ram:BilledQuantity></ram:SpecifiedLineTradeDelivery>"#,
            esc(&l.unit_code),
            num(sign(l.quantity))
        );
        x.push_str("<ram:SpecifiedLineTradeSettlement><ram:ApplicableTradeTax><ram:TypeCode>VAT</ram:TypeCode>");
        let _ = write!(
            x,
            "<ram:CategoryCode>{}</ram:CategoryCode>",
            category_code(cat)
        );
        if cat != TaxCategory::O {
            let _ = write!(
                x,
                "<ram:RateApplicablePercent>{}</ram:RateApplicablePercent>",
                num(rate)
            );
        }
        x.push_str("</ram:ApplicableTradeTax>");
        let _ = write!(
            x,
            "<ram:SpecifiedTradeSettlementLineMonetarySummation><ram:LineTotalAmount>{}</ram:LineTotalAmount></ram:SpecifiedTradeSettlementLineMonetarySummation>",
            amount(sign(net))
        );
        x.push_str("</ram:SpecifiedLineTradeSettlement></ram:IncludedSupplyChainTradeLineItem>");
    }

    x.push_str("<ram:ApplicableHeaderTradeAgreement>");
    let buyer_reference = if s.buyer_reference.trim().is_empty() {
        s.buyer.customer_number.trim()
    } else {
        s.buyer_reference.trim()
    };
    if !buyer_reference.is_empty() || xr {
        let _ = write!(
            x,
            "<ram:BuyerReference>{}</ram:BuyerReference>",
            esc(if buyer_reference.is_empty() {
                "n/a"
            } else {
                buyer_reference
            })
        );
    }

    let seller = &s.seller;
    x.push_str("<ram:SellerTradeParty>");
    if not_subject
        && seller.register_number.trim().is_empty()
        && !seller.tax_number.trim().is_empty()
    {
        let _ = write!(x, "<ram:ID>{}</ram:ID>", esc(seller.tax_number.trim()));
    }
    let _ = write!(x, "<ram:Name>{}</ram:Name>", esc(&seller.name));
    if !seller.register_number.trim().is_empty() {
        let _ = write!(
            x,
            "<ram:SpecifiedLegalOrganization><ram:ID>{}</ram:ID></ram:SpecifiedLegalOrganization>",
            esc(format!("{} {}", seller.register_court, seller.register_number).trim())
        );
    }
    let contact_name = if seller.owner_name.trim().is_empty() {
        seller.name.trim()
    } else {
        seller.owner_name.trim()
    };
    if xr || !seller.phone.is_empty() || !seller.email.is_empty() {
        x.push_str("<ram:DefinedTradeContact>");
        let _ = write!(x, "<ram:PersonName>{}</ram:PersonName>", esc(contact_name));
        if !seller.phone.trim().is_empty() {
            let _ = write!(
                x,
                "<ram:TelephoneUniversalCommunication><ram:CompleteNumber>{}</ram:CompleteNumber></ram:TelephoneUniversalCommunication>",
                esc(seller.phone.trim())
            );
        }
        if !seller.email.trim().is_empty() {
            let _ = write!(
                x,
                "<ram:EmailURIUniversalCommunication><ram:URIID>{}</ram:URIID></ram:EmailURIUniversalCommunication>",
                esc(seller.email.trim())
            );
        }
        x.push_str("</ram:DefinedTradeContact>");
    }
    address(
        &mut x,
        &seller.postal_code,
        &seller.street,
        &seller.city,
        &seller.country,
    );
    if !seller.email.trim().is_empty() {
        let _ = write!(
            x,
            r#"<ram:URIUniversalCommunication><ram:URIID schemeID="EM">{}</ram:URIID></ram:URIUniversalCommunication>"#,
            esc(seller.email.trim())
        );
    }
    if !seller.tax_number.trim().is_empty() {
        let _ = write!(
            x,
            r#"<ram:SpecifiedTaxRegistration><ram:ID schemeID="FC">{}</ram:ID></ram:SpecifiedTaxRegistration>"#,
            esc(seller.tax_number.trim())
        );
    }
    if !seller.vat_id.trim().is_empty() && !not_subject {
        let _ = write!(
            x,
            r#"<ram:SpecifiedTaxRegistration><ram:ID schemeID="VA">{}</ram:ID></ram:SpecifiedTaxRegistration>"#,
            esc(seller.vat_id.trim())
        );
    }
    x.push_str("</ram:SellerTradeParty>");

    let buyer = &s.buyer;
    x.push_str("<ram:BuyerTradeParty>");
    let buyer_name = if buyer.company_name.trim().is_empty() {
        buyer.contact_name.trim()
    } else {
        buyer.company_name.trim()
    };
    let _ = write!(x, "<ram:Name>{}</ram:Name>", esc(buyer_name));
    if !buyer.company_name.trim().is_empty() && !buyer.contact_name.trim().is_empty() {
        let _ = write!(
            x,
            "<ram:DefinedTradeContact><ram:PersonName>{}</ram:PersonName></ram:DefinedTradeContact>",
            esc(buyer.contact_name.trim())
        );
    }
    address(
        &mut x,
        &buyer.postal_code,
        &buyer.street,
        &buyer.city,
        &buyer.country,
    );
    if !buyer.email.trim().is_empty() {
        let _ = write!(
            x,
            r#"<ram:URIUniversalCommunication><ram:URIID schemeID="EM">{}</ram:URIID></ram:URIUniversalCommunication>"#,
            esc(buyer.email.trim())
        );
    }
    if !buyer.vat_id.trim().is_empty() && !not_subject {
        let _ = write!(
            x,
            r#"<ram:SpecifiedTaxRegistration><ram:ID schemeID="VA">{}</ram:ID></ram:SpecifiedTaxRegistration>"#,
            esc(buyer.vat_id.trim())
        );
    }
    x.push_str("</ram:BuyerTradeParty>");
    if !s.order_reference.trim().is_empty() {
        let _ = write!(
            x,
            "<ram:BuyerOrderReferencedDocument><ram:IssuerAssignedID>{}</ram:IssuerAssignedID></ram:BuyerOrderReferencedDocument>",
            esc(s.order_reference.trim())
        );
    }
    if let Some(p) = &s.project {
        let name = p.name.trim();
        let id = if p.number.trim().is_empty() {
            name
        } else {
            p.number.trim()
        };
        let _ = write!(
            x,
            "<ram:SpecifiedProcuringProject><ram:ID>{}</ram:ID><ram:Name>{}</ram:Name></ram:SpecifiedProcuringProject>",
            esc(id),
            esc(name)
        );
    }
    x.push_str("</ram:ApplicableHeaderTradeAgreement>");

    x.push_str("<ram:ApplicableHeaderTradeDelivery>");
    if let ServiceTime::Date { date: d } = &s.service_time {
        let _ = write!(
            x,
            "<ram:ActualDeliverySupplyChainEvent><ram:OccurrenceDateTime>{}</ram:OccurrenceDateTime></ram:ActualDeliverySupplyChainEvent>",
            date(*d)
        );
    }
    x.push_str("</ram:ApplicableHeaderTradeDelivery>");

    x.push_str("<ram:ApplicableHeaderTradeSettlement>");
    let _ = write!(
        x,
        "<ram:PaymentReference>{}</ram:PaymentReference>",
        esc(&format!("Rechnung {}", s.number))
    );
    x.push_str("<ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>");
    let mut means = 0;
    for p in &s.payments {
        match p.kind {
            PaymentKind::Bank => {
                x.push_str(
                    "<ram:SpecifiedTradeSettlementPaymentMeans><ram:TypeCode>58</ram:TypeCode>",
                );
                x.push_str("<ram:PayeePartyCreditorFinancialAccount>");
                let _ = write!(
                    x,
                    "<ram:IBANID>{}</ram:IBANID>",
                    esc(&crate::payment::compact_iban(&p.iban))
                );
                if !p.account_holder.trim().is_empty() {
                    let _ = write!(
                        x,
                        "<ram:AccountName>{}</ram:AccountName>",
                        esc(p.account_holder.trim())
                    );
                }
                x.push_str("</ram:PayeePartyCreditorFinancialAccount>");
                if !p.bic.trim().is_empty() {
                    let _ = write!(
                        x,
                        "<ram:PayeeSpecifiedCreditorFinancialInstitution><ram:BICID>{}</ram:BICID></ram:PayeeSpecifiedCreditorFinancialInstitution>",
                        esc(p.bic.trim())
                    );
                }
                x.push_str("</ram:SpecifiedTradeSettlementPaymentMeans>");
                means += 1;
            }
            PaymentKind::Paypal => {
                let _ = write!(
                    x,
                    "<ram:SpecifiedTradeSettlementPaymentMeans><ram:TypeCode>68</ram:TypeCode><ram:Information>PayPal: paypal.me/{}</ram:Information></ram:SpecifiedTradeSettlementPaymentMeans>",
                    esc(p.paypal_me.trim())
                );
                means += 1;
            }
        }
    }
    if means == 0 {
        x.push_str("<ram:SpecifiedTradeSettlementPaymentMeans><ram:TypeCode>1</ram:TypeCode></ram:SpecifiedTradeSettlementPaymentMeans>");
    }

    for g in &s.totals.groups {
        x.push_str("<ram:ApplicableTradeTax>");
        let _ = write!(
            x,
            "<ram:CalculatedAmount>{}</ram:CalculatedAmount>",
            amount(sign(g.tax))
        );
        x.push_str("<ram:TypeCode>VAT</ram:TypeCode>");
        let reason = exemption(g.category, s.tax_note.as_deref());
        if let Some((text, _)) = &reason {
            let _ = write!(
                x,
                "<ram:ExemptionReason>{}</ram:ExemptionReason>",
                esc(text)
            );
        }
        let _ = write!(
            x,
            "<ram:BasisAmount>{}</ram:BasisAmount>",
            amount(sign(g.net))
        );
        let _ = write!(
            x,
            "<ram:CategoryCode>{}</ram:CategoryCode>",
            category_code(g.category)
        );
        if let Some((_, Some(code))) = &reason {
            let _ = write!(
                x,
                "<ram:ExemptionReasonCode>{code}</ram:ExemptionReasonCode>"
            );
        }
        let _ = write!(
            x,
            "<ram:RateApplicablePercent>{}</ram:RateApplicablePercent>",
            num(g.rate)
        );
        x.push_str("</ram:ApplicableTradeTax>");
    }

    if let ServiceTime::Period { from, to } = &s.service_time {
        let _ = write!(
            x,
            "<ram:BillingSpecifiedPeriod><ram:StartDateTime>{}</ram:StartDateTime><ram:EndDateTime>{}</ram:EndDateTime></ram:BillingSpecifiedPeriod>",
            date(*from),
            date(*to)
        );
    }

    x.push_str("<ram:SpecifiedTradePaymentTerms>");
    let due = s.amount_due();
    let settled = !s.deductions.is_empty() && due.is_zero();
    let terms = if credit_note {
        "Der Betrag wird gutgeschrieben.".to_string()
    } else if settled {
        "Durch Abschläge beglichen.".to_string()
    } else if s.payment_days == 0 {
        "Zahlbar sofort ohne Abzug.".to_string()
    } else {
        format!("Zahlbar bis {} ohne Abzug.", s.due_date.format("%d.%m.%Y"))
    };
    let _ = write!(x, "<ram:Description>{}</ram:Description>", esc(&terms));
    if !credit_note && !settled {
        let _ = write!(
            x,
            "<ram:DueDateDateTime>{}</ram:DueDateDateTime>",
            date(s.due_date)
        );
    }
    x.push_str("</ram:SpecifiedTradePaymentTerms>");

    let t = &s.totals;
    x.push_str("<ram:SpecifiedTradeSettlementHeaderMonetarySummation>");
    let _ = write!(
        x,
        "<ram:LineTotalAmount>{}</ram:LineTotalAmount>",
        amount(sign(t.net_total))
    );
    let _ = write!(
        x,
        "<ram:TaxBasisTotalAmount>{}</ram:TaxBasisTotalAmount>",
        amount(sign(t.net_total))
    );
    let _ = write!(
        x,
        r#"<ram:TaxTotalAmount currencyID="EUR">{}</ram:TaxTotalAmount>"#,
        amount(sign(t.tax_total))
    );
    let _ = write!(
        x,
        "<ram:GrandTotalAmount>{}</ram:GrandTotalAmount>",
        amount(sign(t.gross_total))
    );
    let prepaid = t.gross_total - due;
    if !prepaid.is_zero() {
        let _ = write!(
            x,
            "<ram:TotalPrepaidAmount>{}</ram:TotalPrepaidAmount>",
            amount(sign(prepaid))
        );
    }
    let _ = write!(
        x,
        "<ram:DuePayableAmount>{}</ram:DuePayableAmount>",
        amount(sign(due))
    );
    x.push_str("</ram:SpecifiedTradeSettlementHeaderMonetarySummation>");

    if let Some(orig) = &s.cancels_number {
        let _ = write!(
            x,
            "<ram:InvoiceReferencedDocument><ram:IssuerAssignedID>{}</ram:IssuerAssignedID></ram:InvoiceReferencedDocument>",
            esc(orig)
        );
    }
    // CII erlaubt nur einen Verweis auf eine vorausgegangene Rechnung: die Schlussrechnung nennt den
    // zuletzt abgezogenen Abschlag, alle Abschläge stehen zusätzlich im Hinweis (BT-22).
    if let (None, Some(d)) = (&s.cancels_number, s.deductions.last()) {
        let _ = write!(
            x,
            r#"<ram:InvoiceReferencedDocument><ram:IssuerAssignedID>{}</ram:IssuerAssignedID><ram:FormattedIssueDateTime><qdt:DateTimeString format="102">{}</qdt:DateTimeString></ram:FormattedIssueDateTime></ram:InvoiceReferencedDocument>"#,
            esc(&d.number),
            d.invoice_date.format("%Y%m%d")
        );
    }
    x.push_str("</ram:ApplicableHeaderTradeSettlement>");
    x.push_str("</rsm:SupplyChainTradeTransaction></rsm:CrossIndustryInvoice>\n");
    x
}

fn address(x: &mut String, postal_code: &str, street: &str, city: &str, country: &str) {
    x.push_str("<ram:PostalTradeAddress>");
    let _ = write!(
        x,
        "<ram:PostcodeCode>{}</ram:PostcodeCode>",
        esc(postal_code.trim())
    );
    let _ = write!(x, "<ram:LineOne>{}</ram:LineOne>", esc(street.trim()));
    let _ = write!(x, "<ram:CityName>{}</ram:CityName>", esc(city.trim()));
    let _ = write!(x, "<ram:CountryID>{}</ram:CountryID>", esc(country.trim()));
    x.push_str("</ram:PostalTradeAddress>");
}
