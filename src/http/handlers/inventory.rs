use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{InventoryItem, InventoryMovement};

#[laravel::input(fills = InventoryItem)]
#[validate(authenticated)]
pub struct StoreItem {
    #[fill(skip)]
    profile: Option<String>,
    #[fill(skip)]
    #[validate(one_of(["plain","batch","serial"]))]
    tracking: Option<String>,
    #[validate(max_length(80), unique(InventoryItem::barcode))]
    barcode: Option<String>,
    #[validate(max_length(100))]
    category: Option<String>,
    #[validate(max_length(50))]
    pack_unit: Option<String>,
    #[validate(min_value(1), max_value(1000000))]
    #[fill(skip)]
    pack_size: Option<i64>,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(50), unique(InventoryItem::sku), label = "SKU")]
    sku: Option<String>,
    #[validate(required, max_length(50))]
    unit: String,
    #[validate(required, min_value(0))]
    quantity: i64,
    #[validate(
        required,
        decimal(0, 3),
        min_value(0),
        max_value(9999999999.999),
        label = "unit cost"
    )]
    unit_cost: Decimal,
    #[validate(required, min_value(0), label = "reorder level")]
    reorder_level: i64,
    #[validate(max_length(2000))]
    notes: Option<String>,
}

#[laravel::input(fills = InventoryItem)]
#[validate(authenticated)]
pub struct UpdateItem {
    #[fill(skip)]
    profile: Option<String>,
    #[validate(max_length(80),unique(InventoryItem::barcode,ignore=route("inventory_item")))]
    barcode: Option<String>,
    #[validate(max_length(100))]
    category: Option<String>,
    #[validate(max_length(50))]
    pack_unit: Option<String>,
    #[validate(min_value(1), max_value(1000000))]
    #[fill(skip)]
    pack_size: Option<i64>,
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(50), unique(InventoryItem::sku, ignore = route("inventory_item")), label = "SKU")]
    sku: Option<String>,
    #[validate(required, max_length(50))]
    unit: String,
    #[validate(
        required,
        decimal(0, 3),
        min_value(0),
        max_value(9999999999.999),
        label = "unit cost"
    )]
    unit_cost: Decimal,
    #[validate(required, min_value(0), label = "reorder level")]
    reorder_level: i64,
    #[validate(max_length(2000))]
    notes: Option<String>,
}

pub async fn index(
    laravel::auth::Authenticated(user): laravel::auth::Authenticated<crate::models::User>,
) -> laravel::Result<Page> {
    let items = InventoryItem::query().order_by(InventoryItem::name.asc()).get().await?;

    let warehouses = super::stock::warehouses().await?;
    let warehouse_rules = if user.is_admin() {
        Some(
            db::query!("SELECT id,reservation,count_review,hold_minutes FROM warehouses ORDER BY id")
                .select_as::<(u64, String, Option<Decimal>, Option<i32>)>()
                .await?,
        )
    } else {
        None
    };
    let alert_available = super::policies::value("reorder_basis", None).await? == "available";
    let available = if alert_available {
        db::query!("SELECT item_id,sum(available)::bigint FROM stock_by_location GROUP BY item_id")
            .select_as::<(u64, i64)>()
            .await?
    } else {
        vec![]
    };
    let branches = db::query!("SELECT id,name FROM branches ORDER BY id")
        .select_as::<(u64, String)>()
        .await?;
    Ok(inertia::render(
        "Apps/Inventory/Index",
        props! { items,warehouses,branches,warehouse_rules,available,alert_available },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    let material = super::taxes::material(None).await?;
    Ok(inertia::render(
        "Apps/Inventory/Form",
        props! { item => None::<InventoryItem>,material },
    ))
}

pub async fn store(Valid(form): Valid<StoreItem>) -> laravel::Result<Redirect> {
    let tracking = form.tracking.clone().unwrap_or_else(|| "plain".to_owned());
    if tracking != "plain" && form.quantity != 0 {
        invalid!(quantity=>lang::get!("Start tracked items at zero and receive them with a tracking code."));
    }
    let pack_size = form.pack_size.unwrap_or(1);
    db::transaction(async |_| {
        let profile = form.profile.clone();
        let item = create!(InventoryItem {
            tracking,
            pack_size,
            ..form
        })
        .await?;
        super::taxes::save_material(item.id, profile).await
    })
    .await?;
    Ok(Redirect::to("/inventory").with("status", lang::get!("Item created successfully.")))
}

pub async fn show(item: InventoryItem) -> laravel::Result<Page> {
    let movements = InventoryMovement::query()
        .filter(InventoryMovement::inventory_item_id.eq(item.id))
        .order_by(InventoryMovement::created_at.desc())
        .order_by(InventoryMovement::id.desc())
        .get()
        .await?;

    let id = item.id;
    let balances = super::stock::balances(id).await?;
    let warehouses = super::stock::warehouses().await?;
    let transfer_method = super::policies::value("stock_transfer", None).await?;
    let alert_available = super::policies::value("reorder_basis", None).await? == "available";
    let dispatch_key = db::query!("SELECT gen_random_uuid()::text").scalar::<String>().await?;
    let transfers = db::query!(
        "SELECT id,origin,destination,tag,quantity,received FROM stock_transfers
        WHERE item_id={id} AND received<quantity ORDER BY id"
    )
    .select_as::<(u64, u64, u64, String, i64, i64)>()
    .await?;
    let locations = db::query!(
        "SELECT warehouse_id,threshold::bigint,physical,available FROM stock_by_location WHERE item_id={id} ORDER BY warehouse_id"
    )
    .select_as::<(u64, Option<i64>, i64, i64)>()
    .await?;
    let counts=db::query!("SELECT id,warehouse_id,tag,expected,counted,reason FROM stock_counts WHERE item_id={id} AND approved_by IS NULL AND NOT replaced ORDER BY id DESC").select_as::<(u64,u64,String,i64,i64,String)>().await?;
    Ok(inertia::render(
        "Apps/Inventory/Show",
        props! { item, movements,balances,warehouses,counts,transfers,transfer_method,dispatch_key,locations,alert_available },
    ))
}

pub async fn edit(item: InventoryItem) -> laravel::Result<Page> {
    let material = super::taxes::material(Some(item.id)).await?;
    Ok(inertia::render("Apps/Inventory/Form", props! { item,material }))
}

pub async fn update(item: InventoryItem, Valid(form): Valid<UpdateItem>) -> laravel::Result<Redirect> {
    let pack_size = form.pack_size.unwrap_or(1);
    db::transaction(async |_| {
        let mut locked = super::inventory_movements::lock_item(item.id).await?;
        if locked.quantity > 0 && locked.unit_cost != form.unit_cost {
            invalid!(unit_cost=>lang::get!("The cost of stock on hand is managed by receipts."));
        }
        if locked.quantity > 0 && locked.unit != form.unit {
            invalid!(unit=>lang::get!("The base unit cannot change while stock remains."));
        }
        let profile = form.profile.clone();
        update!(locked { pack_size, ..form }).await?;
        super::taxes::save_material(item.id, profile).await
    })
    .await?;

    Ok(Redirect::to("/inventory").with("status", lang::get!("Item updated successfully.")))
}

pub async fn destroy(item: InventoryItem) -> laravel::Result<Redirect> {
    let id = item.id;
    db::transaction(async |_|{
        let item=super::inventory_movements::lock_item(id).await?;
        if item.quantity!=0 || db::query!("SELECT EXISTS(SELECT 1 FROM sales_order_items WHERE inventory_item_id={id} UNION ALL SELECT 1 FROM purchase_order_items WHERE inventory_item_id={id} UNION ALL SELECT 1 FROM stock_counts WHERE item_id={id} UNION ALL SELECT 1 FROM sales_policies WHERE item={id} UNION ALL SELECT 1 FROM inventory_movements WHERE inventory_item_id={id})").scalar::<bool>().await?==Some(true){
            invalid!(item=>lang::get!("Only unused items with zero stock can be deleted."));
        }
        item.delete().await?;
        Ok(())
    }).await?;

    Ok(Redirect::to("/inventory").with("status", lang::get!("Item deleted successfully.")))
}
