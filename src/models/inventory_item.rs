use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

#[model]
pub struct InventoryItem {
    pub id: u64,
    pub name: String,
    #[default]
    pub tracking: String,
    pub barcode: Option<String>,
    pub category: Option<String>,
    pub pack_unit: Option<String>,
    #[default]
    pub pack_size: i64,
    pub sku: Option<String>,
    pub unit: String,
    #[default]
    pub quantity: i64,
    pub unit_cost: Decimal,
    #[default]
    pub reorder_level: i64,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
