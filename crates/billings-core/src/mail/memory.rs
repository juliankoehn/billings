use super::*;
use std::sync::Mutex;

/// Referenzadapter im Speicher: für Tests und als Vorlage für weitere Adapter.
pub struct MemoryMail {
    id: &'static str,
    accounts: Vec<MailAccount>,
    drafts: Mutex<Vec<MailDraft>>,
}

impl MemoryMail {
    pub fn new(id: &'static str, accounts: Vec<MailAccount>) -> Self {
        Self {
            id,
            accounts,
            drafts: Mutex::new(Vec::new()),
        }
    }

    /// Alle bisher vorbereiteten Mails.
    pub fn drafts(&self) -> Vec<MailDraft> {
        self.drafts.lock().unwrap().clone()
    }
}

impl MailClient for MemoryMail {
    fn id(&self) -> &'static str {
        self.id
    }
    fn name(&self) -> String {
        "Speicher".into()
    }
    fn available(&self) -> bool {
        true
    }
    fn accounts(&self) -> Result<Vec<MailAccount>, MailError> {
        Ok(self.accounts.clone())
    }
    fn compose(&self, draft: &MailDraft) -> Result<(), MailError> {
        self.drafts.lock().unwrap().push(draft.clone());
        Ok(())
    }
}
