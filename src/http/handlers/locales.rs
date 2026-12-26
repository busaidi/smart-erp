use laravel::prelude::*;

#[laravel::input]
#[validate(anyone)]
pub struct UpdateLocale {
    #[validate(required, one_of(["ar", "en"]))]
    locale: String,
}

pub async fn update(session: Session, Valid(form): Valid<UpdateLocale>) -> Redirect {
    session.put("locale", &form.locale);

    Redirect::back()
}
