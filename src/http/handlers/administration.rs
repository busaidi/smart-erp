use crate::models::{AccessEvent, Role, User, role};
use laravel::auth::Authenticated;
use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

#[laravel::query]
pub struct Filter {
    search: Option<String>,
    page: Option<u32>,
    log: Option<u32>,
}

#[derive(db::FromRow, serde::Serialize)]
struct Member {
    id: u64,
    name: String,
    email: String,
    role: String,
    disabled: bool,
}

pub async fn index(Query(filter): Query<Filter>) -> laravel::Result<Page> {
    let search = filter.search.unwrap_or_default();
    let page = filter.page.unwrap_or(1).max(1);
    let log = filter.log.unwrap_or(1).max(1);
    let pattern = format!("%{}%", search.trim());
    let offset = i64::from(page - 1) * 25;
    let mut users = db::query!(
        "SELECT id, name, email, role, disabled FROM users
        WHERE LOWER(name) LIKE LOWER({pattern}) OR LOWER(email) LIKE LOWER({pattern})
        ORDER BY id DESC LIMIT 26 OFFSET {offset}"
    )
    .select_as::<Member>()
    .await?;
    let more = users.len() > 25;
    users.truncate(25);
    let mut memberships = std::collections::HashMap::<u64, Vec<String>>::new();
    let ids: Vec<_> = users.iter().map(|u| u.id).collect();
    if !ids.is_empty() {
        let extras = db::query!(
            "SELECT a.user_id, r.code FROM additional_roles a
            JOIN roles r ON a.role_id=r.id WHERE a.user_id IN ({...ids}) ORDER BY r.id"
        )
        .select_as::<(u64, String)>()
        .await?;
        for (id, code) in extras {
            memberships.entry(id).or_default().push(code);
        }
    }
    let roles = Role::query().order_by(Role::id.asc()).get().await?;
    let mut events = AccessEvent::query()
        .order_by(AccessEvent::id.desc())
        .limit(26)
        .offset((u64::from(log - 1) * 25) as _)
        .get()
        .await?;
    let more_events = events.len() > 25;
    events.truncate(25);
    let available = role::available_permissions();
    Ok(inertia::render(
        "Admin",
        props! {users,roles,memberships,events,available,search,page,log,more,more_events},
    ))
}

fn actor_name(actor: &User) -> String {
    format!("#{} {}", actor.id, actor.name.chars().take(100).collect::<String>())
}

fn saved() -> Redirect {
    Redirect::to("/admin").with("status", lang::get!("Access settings saved."))
}

pub mod users {
    use super::*;

    #[laravel::input]
    #[validate(authenticated)]
    pub struct Store {
        #[validate(required, max_length(100))]
        name: String,
        #[transform(lowercase)]
        #[validate(required, email, max_length(255), unique(User::email))]
        email: String,
        #[validate(required, password, confirmed)]
        password: Password,
        #[serde(default)]
        #[validate(max_items(100))]
        roles: Vec<String>,
    }

    #[laravel::input]
    #[validate(authenticated)]
    pub struct Edit {
        #[validate(required, max_length(255))]
        name: String,
        #[transform(lowercase)]
        #[validate(required,email,max_length(255),unique(User::email,ignore=route("user")))]
        email: String,
        #[serde(default)]
        #[validate(max_items(100))]
        roles: Vec<String>,
        #[validate(required)]
        disabled: bool,
    }

    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        Valid(form): Valid<Store>,
    ) -> laravel::Result<Redirect> {
        db::transaction(async |_| {
            Role::lock_access(Some(actor.id)).await?;
            let roles = Role::resolve(&form.roles).await?;
            let mut user = create!(User {
                name: &form.name,
                email: &form.email,
                password: &form.password
            })
            .await?;
            user.assign(&roles, false).await?;
            AccessEvent::record(
                &actor_name(&actor),
                "user.created",
                &format!("#{}", user.id),
                json!({"name":form.name,"roles":form.roles}),
            )
            .await
        })
        .await?;
        Ok(saved())
    }

    pub async fn update(
        Authenticated(actor): Authenticated<User>,
        user: User,
        Valid(form): Valid<Edit>,
    ) -> laravel::Result<Redirect> {
        db::transaction(async |_| {
            Role::lock_access(Some(actor.id)).await?;
            let mut user = User::query()
                .filter(User::id.eq(user.id))
                .lock_for_update()
                .first_or_fail()
                .await?;
            let before =
                json!({"name":user.name,"email":user.email,"disabled":user.disabled,"roles":user.role_codes().await?});
            let roles = Role::resolve(&form.roles).await?;
            user.assign(&roles, form.disabled).await?;
            if user.email != form.email {
                update!(user {
                    email: &form.email,
                    email_verified_at: None::<laravel::time::Timestamp>
                })
                .await?;
            }
            update!(user { name: &form.name }).await?;
            let after = json!({"name":form.name,"email":form.email,"disabled":form.disabled,"roles":form.roles});
            AccessEvent::record(
                &actor_name(&actor),
                "user.updated",
                &format!("#{}", user.id),
                json!({"before":before,"after":after}),
            )
            .await
        })
        .await?;
        if actor.id == user.id && (form.disabled || !form.roles.iter().any(|r| r == "admin")) {
            return Ok(Redirect::to(if form.disabled { "/" } else { "/dashboard" }));
        }
        Ok(saved())
    }
}

pub mod roles {
    use super::*;

    #[laravel::input]
    #[validate(authenticated)]
    pub struct Form {
        #[validate(required, max_length(60), alpha_dash, ascii)]
        code: String,
        #[validate(required, max_length(100))]
        name: String,
        #[serde(default)]
        #[validate(max_items(64))]
        permissions: Vec<String>,
    }

    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        Valid(form): Valid<Form>,
    ) -> laravel::Result<Redirect> {
        save(&actor, None, form).await
    }
    pub async fn update(
        Authenticated(actor): Authenticated<User>,
        role: Role,
        Valid(form): Valid<Form>,
    ) -> laravel::Result<Redirect> {
        save(&actor, Some(role.id), form).await
    }
    async fn save(actor: &User, id: Option<u64>, form: Form) -> laravel::Result<Redirect> {
        let available = role::available_permissions();
        let mut permissions = std::collections::BTreeSet::new();
        for key in &form.permissions {
            if !available.contains(key) {
                invalid!(permissions => lang::get!("Invalid permission."));
            }
            permissions.insert(key.clone());
            let module = key.split('.').next().unwrap_or_default();
            permissions.insert(format!("{module}.view"));
        }
        let grants = permissions.into_iter().collect::<Vec<_>>().join(",");
        db::transaction(async |_| {
            Role::lock_access(Some(actor.id)).await?;
            let code = &form.code;
            if code == "pending"
                || code == "admin"
                || Role::query()
                    .filter(Role::code.eq(code) & Role::id.ne(id.unwrap_or(0)))
                    .exists()
                    .await?
            {
                invalid!(code=>lang::get!("This role code is reserved or already used."));
            }
            if Role::query()
                .filter(Role::name.eq(&form.name) & Role::id.ne(id.unwrap_or(0)))
                .exists()
                .await?
            {
                invalid!(name=>lang::get!("This role name is already used."));
            }
            let after = json!({"name":form.name,"permissions":grants});
            if let Some(id) = id {
                let mut role = Role::find_or_fail(id).await?;
                laravel::abort_unless(role.code == *code && role.code != "admin", 403)?;
                let before = json!({"name":role.name,"permissions":role.permissions});
                update!(role {
                    name: &form.name,
                    permissions: &grants
                })
                .await?;
                AccessEvent::record(
                    &actor_name(actor),
                    "role.updated",
                    code,
                    json!({"before":before,"after":after}),
                )
                .await
            } else {
                create!(Role {
                    code,
                    name: &form.name,
                    permissions: &grants
                })
                .await?;
                AccessEvent::record(&actor_name(actor), "role.created", code, after).await
            }
        })
        .await?;
        Ok(saved())
    }

    pub async fn destroy(Authenticated(actor): Authenticated<User>, role: Role) -> laravel::Result<Redirect> {
        db::transaction(async |_| {
            Role::lock_access(Some(actor.id)).await?;
            let role = Role::find_or_fail(role.id).await?;
            let id = role.id;
            if matches!(
                role.code.as_str(),
                "admin" | "hr" | "accounting" | "sales" | "purchases" | "inventory"
            ) || User::query().filter(User::role.eq(&role.code)).exists().await?
                || db::query!("SELECT COUNT(*) FROM additional_roles WHERE role_id={id}")
                    .scalar::<i64>()
                    .await?
                    != Some(0)
            {
                invalid!(roles=>lang::get!("Built-in or assigned roles cannot be deleted."));
            }
            AccessEvent::record(
                &actor_name(&actor),
                "role.deleted",
                &role.code,
                json!({"name":role.name,"permissions":role.permissions}),
            )
            .await?;
            role.delete().await?;
            Ok(())
        })
        .await?;
        Ok(saved())
    }
}
