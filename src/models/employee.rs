use laravel::model::model;
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use laravel::time::civil::Date;

#[model]
pub struct Employee {
    pub id: u64,
    pub name: String,
    pub job_title: String,
    pub department: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub salary: Decimal,
    pub hire_date: Date,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
