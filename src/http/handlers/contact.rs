use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::ContactMessage;

#[laravel::input]
#[validate(anyone)]
pub struct Contact {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(required, max_length(150))]
    subject: String,
    #[validate(required, min_length(10), max_length(5000))]
    message: String,
}

pub async fn create() -> Page {
    inertia::render("Contact", props! {})
}

pub async fn store(Valid(form): Valid<Contact>) -> laravel::Result<Redirect> {
    create!(ContactMessage {
        name: &form.name,
        email: &form.email,
        subject: &form.subject,
        message: &form.message,
    })
    .await?;

    Ok(Redirect::to("/contact").with(
        "status",
        lang::get!("Thanks for reaching out! We've received your message and will get back to you soon."),
    ))
}
