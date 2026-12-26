use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Entity {
    pub id: u64,
    pub name: String,
    pub code: Option<String>,
    pub tax_number: Option<String>,
    pub shipping_address: Option<String>,
    pub payment_days: Option<i32>,
    #[serde(skip_serializing)]
    pub credit_limit: Option<laravel::numeric::Decimal>,
    #[serde(skip_serializing)]
    pub attachment: Option<String>,
    pub kind: String,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub address: Option<String>,
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
