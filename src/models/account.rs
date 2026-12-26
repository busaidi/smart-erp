use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

#[model]
pub struct Account {
    pub id: u64,
    pub code: String,
    pub name: String,
    pub name_en: Option<String>,
    pub kind: String,
    pub parent_id: Option<u64>,
    #[default]
    pub is_group: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub parent: BelongsTo<Option<Account>>,
}
