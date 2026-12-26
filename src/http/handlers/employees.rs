use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::models::Employee;

#[laravel::input(fills = Employee)]
#[validate(authenticated)]
pub struct EmployeeForm {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255), label = "job title")]
    job_title: String,
    #[validate(required, max_length(255))]
    department: String,
    #[validate(email, max_length(255))]
    email: Option<String>,
    #[validate(max_length(50))]
    phone: Option<String>,
    #[validate(required, decimal(0, 3), min_value(0), max_value(9999999999.999))]
    salary: Decimal,
    #[validate(required, label = "hire date")]
    hire_date: Date,
}

pub async fn index() -> laravel::Result<Page> {
    let employees = Employee::query().order_by(Employee::name.asc()).get().await?;

    Ok(inertia::render("Apps/Employees/Index", props! { employees }))
}

pub async fn create() -> Page {
    inertia::render("Apps/Employees/Form", props! { employee => None::<Employee> })
}

pub async fn store(Valid(form): Valid<EmployeeForm>) -> laravel::Result<Redirect> {
    create!(Employee { ..form }).await?;

    Ok(Redirect::to("/employees").with("status", lang::get!("Employee created successfully.")))
}

pub async fn edit(employee: Employee) -> Page {
    inertia::render("Apps/Employees/Form", props! { employee })
}

pub async fn update(mut employee: Employee, Valid(form): Valid<EmployeeForm>) -> laravel::Result<Redirect> {
    update!(employee { ..form }).await?;

    Ok(Redirect::to("/employees").with("status", lang::get!("Employee updated successfully.")))
}

pub async fn destroy(employee: Employee) -> laravel::Result<Redirect> {
    let id = employee.id;
    if laravel::db::query!("SELECT employee_id FROM employment WHERE employee_id={id}")
        .scalar::<u64>()
        .await?
        .is_some()
    {
        laravel::validation::invalid!(status=>lang::get!("This employee has a contract."));
    }
    employee.delete().await?;

    Ok(Redirect::to("/employees").with("status", lang::get!("Employee deleted successfully.")))
}
