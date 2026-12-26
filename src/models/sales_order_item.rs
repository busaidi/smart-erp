use laravel::model::{BelongsTo, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{InventoryItem, SalesOrder};

#[model]
pub struct SalesOrderItem {
    pub id: u64,
    pub sales_order_id: u64,
    pub inventory_item_id: u64,
    pub quantity: i64,
    #[default]
    pub delivered: i64,
    pub unit_price: Decimal,
    #[default]
    pub warehouse_id: u64,
    pub tag: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub sales_order: BelongsTo<SalesOrder>,
    #[belongs_to]
    pub inventory_item: BelongsTo<InventoryItem>,
}

impl SalesOrderItem {
    pub fn total(&self) -> Decimal {
        &self.unit_price * Decimal::from(self.quantity)
    }
}
