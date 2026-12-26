use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct ContactMessage {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub subject: String,
    pub message: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
