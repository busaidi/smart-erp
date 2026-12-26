use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::Entity;
use laravel::{db, storage};

#[laravel::input(fills = Entity)]
#[validate(authenticated)]
pub struct EntityForm {
    #[validate(max_length(50))]
    code: Option<String>,
    #[validate(max_length(50))]
    tax_number: Option<String>,
    #[validate(max_length(255))]
    shipping_address: Option<String>,
    #[validate(min_value(0), max_value(3650))]
    payment_days: Option<i32>,
    #[validate(decimal(0, 3), min_value(0), max_value(9999999999.999))]
    credit_limit: Option<laravel::numeric::Decimal>,
    #[fill(skip)]
    #[validate(mimes("pdf", "jpg", "png"), max_kilobytes(5120))]
    attachment: Option<laravel::http::UploadedFile>,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, one_of(["customer", "supplier", "both"]), label = "type")]
    kind: String,
    #[validate(max_length(50))]
    phone: Option<String>,
    #[validate(email, max_length(255))]
    email: Option<String>,
    #[validate(max_length(255))]
    address: Option<String>,
    #[validate(max_length(2000))]
    notes: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let entities = Entity::query().order_by(Entity::name.asc()).get().await?;

    Ok(inertia::render("Apps/Entities/Index", props! { entities }))
}

pub async fn create() -> Page {
    inertia::render("Apps/Entities/Form", props! { entity => None::<Entity> })
}

pub async fn store(Valid(form): Valid<EntityForm>) -> laravel::Result<Redirect> {
    save(None, form).await?;

    Ok(Redirect::to("/entities").with("status", lang::get!("Entity created successfully.")))
}

pub async fn edit(entity: Entity) -> Page {
    let attached = entity.attachment.is_some();
    let credit_limit = entity.credit_limit.clone();
    inertia::render("Apps/Entities/Form", props! { entity,attached,credit_limit })
}

pub async fn update(entity: Entity, Valid(form): Valid<EntityForm>) -> laravel::Result<Redirect> {
    save(Some(entity.id), form).await?;

    Ok(Redirect::to("/entities").with("status", lang::get!("Entity updated successfully.")))
}

async fn save(id: Option<u64>, form: EntityForm) -> laravel::Result<()> {
    let upload = match &form.attachment {
        Some(file) => Some(file.store("entities").disk("local").await?),
        None => None,
    };
    let result = db::transaction(async |_| {
        let mut old = None;
        if let Some(code) = form.code.as_deref() {
            db::query!("SELECT pg_advisory_xact_lock(hashtext({code}))")
                .statement()
                .await?;
            if db::query!("SELECT id FROM entities WHERE code={code} AND id IS DISTINCT FROM {id}")
                .scalar::<u64>()
                .await?
                .is_some()
            {
                laravel::validation::invalid!(code=>lang::get!("Use a unique entity code."));
            }
        }
        if let Some(id) = id {
            let mut entity = Entity::query()
                .filter(Entity::id.eq(id))
                .lock_for_update()
                .first_or_fail()
                .await?;
            if upload.is_some() {
                old = entity.attachment.clone();
                update!(entity { attachment: &upload }).await?;
            }
            update!(entity { ..&form }).await?;
        } else {
            create!(Entity {
                attachment: &upload,
                ..&form
            })
            .await?;
        }
        Ok(old)
    })
    .await;
    if let Some(path) = match &result {
        Ok(old) => old,
        Err(_) => &upload,
    } {
        storage::disk("local")?.delete(path).await?;
    }
    result.map(|_| ())
}

pub mod attachment {
    use super::*;
    pub async fn show(entity: Entity) -> laravel::Result<storage::FileResponse> {
        let path = entity.attachment.as_deref().ok_or_else(|| laravel::abort(404))?;
        storage::disk("local")?.download(path)
    }
}

pub async fn destroy(entity: Entity) -> laravel::Result<Redirect> {
    let old=laravel::db::transaction(async |_|{
        let id=entity.id;
        let entity=Entity::query().filter(Entity::id.eq(id)).lock_for_update().first_or_fail().await?;
        if laravel::db::query!("SELECT EXISTS(SELECT 1 FROM sales_orders WHERE entity_id={id} UNION ALL SELECT 1 FROM purchase_orders WHERE entity_id={id} UNION ALL SELECT 1 FROM order_proposals WHERE entity_id={id} UNION ALL SELECT 1 FROM treasury_vouchers WHERE entity_id={id})").scalar::<bool>().await?==Some(true){
            laravel::validation::invalid!(entity=>lang::get!("This entity is linked to an order."));
        }
        if laravel::db::query!("SELECT id FROM sales_policies WHERE customer={id} LIMIT 1").scalar::<u64>().await?.is_some(){
            laravel::validation::invalid!(entity=>lang::get!("Remove the customer sales policy first."));
        }
        let path=entity.attachment.clone();
        entity.delete().await?;
        Ok(path)
    }).await?;
    if let Some(path) = old {
        storage::disk("local")?.delete(&path).await?;
    }

    Ok(Redirect::to("/entities").with("status", lang::get!("Entity deleted successfully.")))
}
