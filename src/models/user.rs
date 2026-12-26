use laravel::auth::{Authenticatable, RememberToken, TwoFactorCredentials};
use laravel::crypt::Encrypted;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    #[default]
    pub role: String,
    #[default]
    pub disabled: bool,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[serde(skip)]
    pub two_factor: Option<Encrypted<TwoFactorCredentials>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy)]
pub enum Module {
    Entities,
    Inventory,
    Accounting,
    Employees,
    Sales,
    Purchases,
    Reports,
    Pos,
    Crm,
    Assets,
    Projects,
    Manufacturing,
    Currencies,
}

impl Module {
    pub fn key(self) -> &'static str {
        use Module::*;
        match self {
            Entities => "entities",
            Inventory => "inventory",
            Accounting => "accounting",
            Employees => "employees",
            Sales => "sales",
            Purchases => "purchases",
            Pos => "pos",
            Crm => "crm",
            Assets => "assets",
            Projects => "projects",
            Manufacturing => "manufacturing",
            Currencies => "currencies",
            Reports => "reports",
        }
    }
}

pub struct UserPolicy;

#[laravel::auth::policy]
impl UserPolicy {
    pub fn manage(user: &User) -> bool {
        user.is_admin()
    }

    pub async fn access(user: &User, permission: &String) -> laravel::Result<laravel::auth::Access> {
        use laravel::auth::Access;
        Ok(if user.is_admin() || user.permissions().await?.contains(permission) {
            Access::allow()
        } else {
            Access::deny("Permission denied.")
        })
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    pub fn with_role(self, role: &'static str) -> Self {
        self.state(move |user, _| user.role(role))
    }

    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
