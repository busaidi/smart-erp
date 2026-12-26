use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::Entity;

#[model]
pub struct PurchaseOrder {
    pub id: u64,
    pub entity_id: u64,
    pub order_number: String,
    #[default]
    pub status: String,
    #[default]
    pub was_approved: bool,
    pub order_date: Date,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub entity: BelongsTo<Entity>,
}
