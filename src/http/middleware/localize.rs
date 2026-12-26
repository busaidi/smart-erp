use laravel::http::{Next, middleware};
use laravel::lang;
use laravel::prelude::*;

#[middleware]
pub async fn set_locale(request: Request, next: Next) -> Response {
    let locale = request
        .session()
        .ok()
        .and_then(|session| session.get::<String>("locale"))
        .filter(|locale| matches!(locale.as_str(), "ar" | "en"))
        .unwrap_or_else(lang::locale);

    lang::set_locale(locale.clone());
    laravel::view::share("locale", locale.clone());
    laravel::view::share("dir", if locale == "ar" { "rtl" } else { "ltr" });

    next.run(request).await
}
