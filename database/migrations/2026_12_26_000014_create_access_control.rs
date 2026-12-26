use laravel::db::{self,Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema().alter("users", |table| {
        table.boolean("disabled").default(false);
    }).await?;
    tx.schema().create("roles", |table| {
        table.id();
        table.string("code").unique();
        table.string("name").unique();
        table.text("permissions");
        table.timestamps();
    }).await?;
    tx.schema().create("additional_roles", |table| {
        table.id();
        table.foreign_id("user_id").constrained().cascade_on_delete();
        table.foreign_id("role_id").constrained();
        table.unique(["user_id","role_id"]);
    }).await?;
    tx.schema().create("access_events", |table| {
        table.id();
        table.string("actor");
        table.string("action");
        table.string("target");
        table.text("details");
        table.timestamps();
    }).await?;
    for (code, name, modules) in [
        ("admin","مدير النظام",""),
        ("accounting","المحاسبة","accounting"),
        ("hr","الموارد البشرية","employees"),
        ("inventory","المخزون","inventory"),
        ("sales","المبيعات","sales entities"),
        ("purchases","المشتريات","purchases entities"),
    ] {
        let mut grants = Vec::new();
        for module in modules.split_whitespace() {
            for action in ["view","create","update","delete","approve"] {
                if action != "approve" || matches!(module,"accounting"|"sales"|"purchases") {
                    grants.push(format!("{module}.{action}"));
                }
            }
        }
        let permissions=grants.join(",");
        db::query!(tx, "INSERT INTO roles (code,name,permissions,created_at,updated_at) VALUES ({code},{name},{permissions},CURRENT_TIMESTAMP,CURRENT_TIMESTAMP)").insert().await?;
    }
    Ok(())
}
