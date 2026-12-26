use laravel::model::{BelongsTo, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{InventoryItem, PurchaseOrder};

#[model]
pub struct PurchaseOrderItem {
    pub id: u64,
    pub purchase_order_id: u64,
    pub inventory_item_id: u64,
    pub quantity: i64,
    #[default]
    pub delivered: i64,
    pub unit_cost: Decimal,
    #[default]
    pub warehouse_id: u64,
    pub tag: Option<String>,
    pub expires: Option<laravel::time::civil::Date>,
    #[default]
    pub expenses: Decimal,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub purchase_order: BelongsTo<PurchaseOrder>,
    #[belongs_to]
    pub inventory_item: BelongsTo<InventoryItem>,
}

impl PurchaseOrderItem {
    pub fn total(&self) -> Decimal {
        &self.unit_cost * Decimal::from(self.quantity)
    }
}
