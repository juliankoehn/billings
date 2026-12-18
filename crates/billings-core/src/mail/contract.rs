use super::*;

/// Konformitätstest für jeden Adapter, der ohne echtes Mailprogramm laufen kann
/// (Speicheradapter, Adapter mit Attrappe). Panict bei einem Verstoß gegen [`MailClient`].
pub fn assert_mail_client_contract(client: &dyn MailClient) {
    assert!(!client.id().is_empty(), "id darf nicht leer sein");
    assert!(!client.name().is_empty(), "name darf nicht leer sein");
    assert!(
        client.available(),
        "Adapter meldet sich als nicht verfügbar"
    );
    let accounts = client.accounts().unwrap();
    let mut ids: Vec<_> = accounts.iter().map(|a| &a.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(
        ids.len(),
        accounts.len(),
        "Konto-Kennungen müssen eindeutig sein"
    );
    let draft = MailDraft {
        to: vec!["empfaenger@example.org".into()],
        subject: "Betreff mit Umlauten äöü".into(),
        body: "Zeile 1\n\nZeile 3".into(),
        attachment: std::env::temp_dir().join("billings-contract.pdf"),
        account: accounts.first().map(|a| a.id.clone()),
    };
    client.compose(&draft).unwrap();
}
