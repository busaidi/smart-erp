use super::User;
use laravel::db;
use laravel::lang;
use laravel::model::{create, model};
use laravel::time::Timestamp;
use laravel::validation::invalid;
use std::collections::BTreeSet;

#[model]
pub struct Role {
    pub id: u64,
    pub code: String,
    pub name: String,
    pub permissions: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct AccessEvent {
    pub id: u64,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub details: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl AccessEvent {
    pub async fn record(actor: &str, action: &str, target: &str, details: serde_json::Value) -> laravel::Result<()> {
        create!(AccessEvent {
            actor,
            action,
            target,
            details: details.to_string()
        })
        .await?;
        Ok(())
    }
}

pub const MODULES: &[&str] = &[
    "entities",
    "sales",
    "purchases",
    "inventory",
    "accounting",
    "employees",
    "reports",
    "pos",
    "crm",
    "assets",
    "projects",
    "manufacturing",
    "currencies",
];
pub const ACTIONS: &[&str] = &["view", "create", "update", "delete", "approve"];

pub fn available_permissions() -> BTreeSet<String> {
    let mut permissions = BTreeSet::new();
    permissions.insert("reports.payroll".to_owned());
    permissions.insert("employees.payroll".to_owned());
    permissions.insert("reports.costs".to_owned());
    permissions.insert("accounting.periods".to_owned());
    for key in [
        "accounting.taxes",
        "accounting.prepare_vat",
        "accounting.review_vat",
        "accounting.close_vat",
        "accounting.reopen_vat",
        "sales.tax_override",
        "purchases.tax_override",
    ] {
        permissions.insert(key.to_owned());
    }
    for &module in MODULES {
        for &action in ACTIONS {
            if matches!(
                module,
                "pos" | "crm" | "assets" | "projects" | "manufacturing" | "currencies"
            ) && (action == "delete" || (module == "currencies" && action == "update"))
            {
                continue;
            }
            if module == "reports" && action != "view" {
                continue;
            }
            if action == "approve"
                && !matches!(module, "sales" | "purchases" | "accounting" | "inventory" | "employees")
            {
                continue;
            }
            permissions.insert(format!("{module}.{action}"));
        }
    }
    permissions
}

impl Role {
    // Serialize all access changes, including the CLI, on the permanent admin role.
    pub async fn lock_access(actor: Option<u64>) -> laravel::Result<()> {
        Role::query()
            .filter(Role::code.eq("admin"))
            .lock_for_update()
            .first_or_fail()
            .await?;
        if let Some(id) = actor {
            laravel::abort_unless(User::find_or_fail(id).await?.is_admin(), 403)?;
        }
        Ok(())
    }

    pub async fn resolve(codes: &[String]) -> laravel::Result<Vec<Role>> {
        if codes.is_empty() {
            return Ok(vec![]);
        }
        let mut roles = Role::query().filter(Role::code.is_in(codes.to_vec())).get().await?;
        if roles.len() != codes.len() {
            invalid!(roles => lang::get!("Select valid roles without duplicates."));
        }
        roles.sort_by_key(|r| (r.code != "admin", r.id));
        Ok(roles)
    }
}

impl User {
    pub fn is_admin(&self) -> bool {
        !self.disabled && self.role == "admin"
    }

    pub async fn scoped(&self) -> laravel::Result<bool> {
        let id = self.id;
        Ok(!self.is_admin()
            && db::query!("SELECT EXISTS(SELECT 1 FROM warehouse_access WHERE user_id={id})")
                .scalar::<bool>()
                .await?
                == Some(true))
    }
    pub async fn permissions(&self) -> laravel::Result<BTreeSet<String>> {
        if self.scoped().await? {
            return Ok(BTreeSet::new());
        }
        self.role_permissions().await
    }
    pub async fn role_permissions(&self) -> laravel::Result<BTreeSet<String>> {
        if self.disabled || self.role == "pending" {
            return Ok(BTreeSet::new());
        }
        if self.is_admin() {
            return Ok(available_permissions());
        }
        let id = self.id;
        let code = &self.role;
        let sets = db::query!(
            "SELECT permissions FROM roles WHERE code={code} OR id IN
            (SELECT role_id FROM additional_roles WHERE user_id={id})"
        )
        .select_as::<String>()
        .await?;
        Ok(sets
            .iter()
            .flat_map(|set| set.split(','))
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect())
    }

    pub async fn role_codes(&self) -> laravel::Result<Vec<String>> {
        let id = self.id;
        let mut codes = Vec::new();
        if self.role != "pending" {
            codes.push(self.role.clone());
        }
        codes.extend(db::query!("SELECT r.code FROM roles r JOIN additional_roles a ON a.role_id=r.id WHERE a.user_id={id} ORDER BY r.id").select_as::<String>().await?);
        Ok(codes)
    }

    pub async fn assign(&mut self, roles: &[Role], disabled: bool) -> laravel::Result<()> {
        let primary = roles.first().map_or("pending", |r| r.code.as_str());
        if self.is_admin()
            && (primary != "admin" || disabled)
            && !User::query()
                .filter(User::id.ne(self.id) & User::role.eq("admin") & User::disabled.eq(false))
                .exists()
                .await?
        {
            invalid!(roles => lang::get!("Keep at least one active administrator."));
        }
        let id = self.id;
        db::query!("DELETE FROM additional_roles WHERE user_id={id}")
            .delete()
            .await?;
        for role in roles.iter().skip(1) {
            let role_id = role.id;
            db::query!("INSERT INTO additional_roles (user_id,role_id) VALUES ({id},{role_id})")
                .insert()
                .await?;
        }
        let user = self;
        laravel::model::update!(user {
            role: primary,
            disabled
        })
        .await?;
        Ok(())
    }
}
