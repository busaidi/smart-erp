use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::InventoryItem;

#[model]
pub struct InventoryMovement {
    pub id: u64,
    pub inventory_item_id: u64,
    pub kind: String,
    pub quantity: i64,
    pub note: Option<String>,
    #[default]
    pub warehouse_id: u64,
    pub tag: Option<String>,
    pub expires: Option<laravel::time::civil::Date>,
    pub actor_id: Option<u64>,
    pub unit_cost: Option<laravel::numeric::Decimal>,
    pub source: Option<String>,
    pub document_id: Option<u64>,
    pub line_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub inventory_item: BelongsTo<InventoryItem>,
}
