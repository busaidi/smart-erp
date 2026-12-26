use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::{Timestamp, civil::Date};

#[model]
pub struct JournalEntry {
    pub id: u64,
    pub entry_date: Date,
    pub description: String,
    pub reference: Option<String>,
    pub cost_center: Option<String>,
    pub attachment: Option<String>,
    #[default]
    pub status: String,
    #[default]
    pub revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct JournalEntryLine {
    pub id: u64,
    pub journal_entry_id: u64,
    pub account_id: u64,
    pub description: Option<String>,
    pub debit: Decimal,
    pub credit: Decimal,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
