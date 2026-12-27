use crate::http::handlers::administration::{self, roles, users};
use crate::http::handlers::settings;
use crate::http::handlers::taxes;
use crate::http::middleware::{require_action, require_admin, require_module};
use crate::models::Module;
use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    about, account_entries, accounting, accounts, auth, contact, dashboard, employees, entities, home, inventory,
    inventory_movements, locales, profile, purchase_order_items, purchase_order_status, purchase_orders, reports,
    sales_order_items, sales_order_status, sales_orders,
};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/about", about::show);

    route.get("/contact", contact::create);
    route
        .post("/contact", contact::store)
        .middleware(Throttle::per_minute(5).bucket("contact"));

    route.post("/locale", locales::update);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/register", auth::registrations::create);
        route.post("/register", auth::registrations::store);

        route.get("/login", auth::sessions::create);
        route.get("/two-factor-challenge", auth::sessions::show_challenge);
        route.post("/two-factor-challenge", auth::sessions::challenge);
        route
            .post("/login", auth::sessions::store)
            .middleware(Throttle::per_minute(20).bucket("login"));

        route.get("/forgot-password", auth::password_reset_links::create);
        route
            .post("/forgot-password", auth::password_reset_links::store)
            .middleware(Throttle::per_minute(6).bucket("forgot-password"));

        route.get("/reset-password/{token}", auth::password_resets::create);
        route
            .post("/reset-password", auth::password_resets::store)
            .middleware(Throttle::per_minute(6).bucket("reset-password"));
    });

    route.middleware(Authenticate).group(|route| {
        use crate::http::handlers::operations;
        route
            .get("/pos", operations::pos::index)
            .middleware(require_action("pos.view"));
        route
            .post("/pos", operations::pos::store)
            .middleware(require_action("pos.create"));
        route
            .put("/pos", operations::pos::update)
            .middleware(require_action("pos.update"));
        route
            .get("/crm", operations::crm::index)
            .middleware(require_action("crm.view"));
        route
            .post("/crm", operations::crm::store)
            .middleware(require_action("crm.create"));
        route
            .put("/crm", operations::crm::update)
            .middleware(require_action("crm.update"));
        route
            .get("/assets", operations::assets::index)
            .middleware(require_action("assets.view"));
        route
            .post("/assets", operations::assets::store)
            .middleware(require_action("assets.create"));
        route
            .put("/assets", operations::assets::update)
            .middleware(require_action("assets.update"));
        route
            .get("/projects", operations::projects::index)
            .middleware(require_action("projects.view"));
        route
            .post("/projects", operations::projects::store)
            .middleware(require_action("projects.create"));
        route
            .put("/projects", operations::projects::update)
            .middleware(require_action("projects.update"));
        route
            .get("/manufacturing", operations::manufacturing::index)
            .middleware(require_action("manufacturing.view"));
        route
            .post("/manufacturing", operations::manufacturing::store)
            .middleware(require_action("manufacturing.create"));
        route
            .put("/manufacturing", operations::manufacturing::update)
            .middleware(require_action("manufacturing.update"));
        route
            .get("/currencies", operations::currencies::index)
            .middleware(require_action("currencies.view"));
        route
            .post("/currencies", operations::currencies::store)
            .middleware(require_action("currencies.create"));
        route.get("/dashboard", dashboard::show);
        route.get("/profile", profile::show);
        route.put("/profile", profile::update);
        route.get("/security", crate::http::handlers::security::index);
        route
            .post("/security", crate::http::handlers::security::store)
            .middleware(Throttle::per_minute(8).bucket("security"));
        route.get("/work", crate::http::handlers::controls::index);
        use crate::http::handlers::payroll;
        route.get("/payslips", payroll::personal::index);
        route
            .get("/employees/payroll", payroll::index)
            .middleware(require_action("employees.view"));
        route
            .post("/employees/contracts", payroll::contracts::store)
            .middleware(require_action("employees.update"));
        route
            .post("/employees/attendance", payroll::attendance::store)
            .middleware(require_action("employees.update"));
        route
            .post("/employees/payroll", payroll::store)
            .middleware(require_action("employees.payroll"));
        route
            .post("/employees/payroll/review", payroll::review::store)
            .middleware(require_action("employees.approve"));
        route.post("/logout", auth::sessions::destroy);
        route.middleware(require_admin).group(|route| {
            route.post("/warehouses/policy", crate::http::handlers::stock::warehouse_policy);
            route.get("/admin", administration::index);
            route.post("/admin/sales-policy", crate::http::handlers::sales_policy::store);
            route.post("/admin/controls", crate::http::handlers::controls::store);
            route.get("/admin/settings/policies", crate::http::handlers::policies::index);
            route.post("/admin/settings/policies", crate::http::handlers::policies::store);
            route.post("/admin/settings/opening", crate::http::handlers::opening::store);
            route.put("/admin/settings", settings::update);
            route.post("/admin/settings/branches", settings::branch);
            route.post("/admin/settings/accounts", settings::mapping);
            route.post("/admin/users", users::store);
            route.put("/admin/users/{user}", users::update);
            route.post("/admin/roles", roles::store);
            route.put("/admin/roles/{role}", roles::update);
            route.delete("/admin/roles/{role}", roles::destroy);
        });

        route
            .post("/admin/settings/periods", settings::period)
            .middleware(require_action("accounting.periods"));
        route
            .get("/admin/settings", settings::index)
            .middleware(require_action("accounting.periods"));
        route.middleware(require_module(Module::Entities)).group(|route| {
            route.get("/entities", entities::index);
            route.get("/entities/create", entities::create);
            route.post("/entities", entities::store);
            route.get("/entities/{entity}/edit", entities::edit);
            route.get("/entities/{entity}/attachment", entities::attachment::show);
            route.put("/entities/{entity}", entities::update);
            route.patch("/entities/{entity}", entities::update);
            route.delete("/entities/{entity}", entities::destroy);
        });
        route.middleware(require_module(Module::Inventory)).group(|route| {
            route.get("/inventory", inventory::index);
            route.get("/inventory/create", inventory::create);
            route.post("/inventory", inventory::store);
            route
                .post(
                    "/inventory/{inventory_item}/reorder",
                    crate::http::handlers::stock::reorder,
                )
                .middleware(require_action("inventory.update"));
            route.get("/inventory/{inventory_item}", inventory::show);
            route.get("/inventory/{inventory_item}/edit", inventory::edit);
            route.put("/inventory/{inventory_item}", inventory::update);
            route.patch("/inventory/{inventory_item}", inventory::update);
            route.delete("/inventory/{inventory_item}", inventory::destroy);
        });
        route
            .post("/warehouses", crate::http::handlers::stock::create_warehouse)
            .middleware(require_action("inventory.create"));
        route
            .post(
                "/inventory/{inventory_item}/counts",
                crate::http::handlers::stock::count,
            )
            .middleware(require_action("inventory.update"));
        route
            .post(
                "/inventory/{inventory_item}/counts/approve",
                crate::http::handlers::stock::approve,
            )
            .middleware(require_action("inventory.approve"));
        route
            .post("/inventory/{inventory_item}/movements", inventory_movements::store)
            .middleware(require_action("inventory.update"));
        route
            .post(
                "/accounting/entries/{journal_entry}/post",
                account_entries::posting::store,
            )
            .middleware(require_action("accounting.approve"));
        route.middleware(require_action("accounting.approve")).group(|route| {
            route.post("/accounting/treasury", crate::http::handlers::treasury::store);
            route.post(
                "/accounting/treasury/allocations",
                crate::http::handlers::treasury::allocations::store,
            );
            route.post(
                "/accounting/treasury/corrections",
                crate::http::handlers::treasury::corrections::store,
            );
        });
        route.middleware(require_module(Module::Accounting)).group(|route| {
            route.get("/reports/financial", crate::http::handlers::financial_reports::index);
            route.get("/accounting", accounting::index);
            route.get("/accounting/treasury", crate::http::handlers::treasury::index);
            route.get("/accounting/accounts/create", accounts::create);
            route.post("/accounting/accounts", accounts::store);
            route.get("/accounting/accounts/{account}/edit", accounts::edit);
            route.put("/accounting/accounts/{account}", accounts::update);
            route.patch("/accounting/accounts/{account}", accounts::update);
            route.delete("/accounting/accounts/{account}", accounts::destroy);

            route.get("/accounting/entries/create", account_entries::create);
            route.post("/accounting/entries", account_entries::store);
            route.get("/accounting/entries/{journal_entry}", account_entries::show);
            route.get("/accounting/entries/{journal_entry}/edit", account_entries::edit);
            route.put("/accounting/entries/{journal_entry}", account_entries::update);
            route.patch("/accounting/entries/{journal_entry}", account_entries::update);
            route.delete("/accounting/entries/{journal_entry}", account_entries::destroy);
            route.get(
                "/accounting/entries/{journal_entry}/attachment",
                account_entries::attachment::show,
            );
        });
        route.middleware(require_module(Module::Employees)).group(|route| {
            route.get("/employees", employees::index);
            route.get("/employees/create", employees::create);
            route.post("/employees", employees::store);
            route.get("/employees/{employee}/edit", employees::edit);
            route.put("/employees/{employee}", employees::update);
            route.patch("/employees/{employee}", employees::update);
            route.delete("/employees/{employee}", employees::destroy);
        });
        route
            .get("/accounting/taxes", taxes::index)
            .middleware(require_action("accounting.view"));
        route
            .get("/accounting/vat", crate::http::handlers::vat::index)
            .middleware(require_action("accounting.view"));
        route
            .post("/accounting/vat", crate::http::handlers::vat::store)
            .middleware(require_action("accounting.view"));
        route
            .post("/accounting/taxes", taxes::store)
            .middleware(require_action("accounting.taxes"));
        route
            .post("/accounting/taxes/options", taxes::options)
            .middleware(require_action("accounting.taxes"));
        route.middleware(require_module(Module::Sales)).group(|route| {
            route.get("/sales", sales_orders::index);
            route.get("/sales/create", sales_orders::create);
            route.post("/sales", sales_orders::store);
            route.get("/sales/{sales_order}", sales_orders::show);
            route.get("/sales/{sales_order}/edit", sales_orders::edit);
            route.put("/sales/{sales_order}", sales_orders::update);
            route.patch("/sales/{sales_order}", sales_orders::update);
            route.delete("/sales/{sales_order}", sales_orders::destroy);
        });
        route.middleware(require_action("sales.update")).group(|route| {
            route.post("/sales/{sales_order}/items", sales_order_items::store);
            route.post(
                "/sales/{sales_order}/proposals",
                crate::http::handlers::proposals::sales::store,
            );
            route.delete(
                "/sales/{sales_order}/items/{sales_order_item}",
                sales_order_items::destroy,
            );
        });
        route
            .post("/sales/{sales_order}/status", sales_order_status::update)
            .middleware(require_action("sales.approve"));
        route
            .post(
                "/sales/{sales_order}/documents",
                crate::http::handlers::billing::sales::store,
            )
            .middleware(require_action("sales.approve"));
        route
            .post(
                "/purchases/{purchase_order}/documents",
                crate::http::handlers::billing::purchases::store,
            )
            .middleware(require_action("purchases.approve"));
        route.middleware(require_module(Module::Purchases)).group(|route| {
            route.get("/purchases", purchase_orders::index);
            route.get("/purchases/create", purchase_orders::create);
            route.post("/purchases", purchase_orders::store);
            route.get("/purchases/{purchase_order}", purchase_orders::show);
            route.get("/purchases/{purchase_order}/edit", purchase_orders::edit);
            route.put("/purchases/{purchase_order}", purchase_orders::update);
            route.patch("/purchases/{purchase_order}", purchase_orders::update);
            route.delete("/purchases/{purchase_order}", purchase_orders::destroy);
        });
        route.middleware(require_action("purchases.update")).group(|route| {
            route.post(
                "/purchases/{purchase_order}/expenses",
                crate::http::handlers::stock::expenses,
            );
            route.post("/purchases/{purchase_order}/items", purchase_order_items::store);
            route.post(
                "/purchases/{purchase_order}/proposals",
                crate::http::handlers::proposals::purchases::store,
            );
            route.delete(
                "/purchases/{purchase_order}/items/{purchase_order_item}",
                purchase_order_items::destroy,
            );
        });
        route
            .post(
                "/sales/{sales_order}/prices",
                crate::http::handlers::proposals::prices::store,
            )
            .middleware(require_action("sales.approve"));
        route
            .post(
                "/purchases/{purchase_order}/invoice-reviews",
                crate::http::handlers::billing::purchases::review,
            )
            .middleware(require_action("purchases.approve"));
        route
            .post("/purchases/{purchase_order}/status", purchase_order_status::update)
            .middleware(require_action("purchases.approve"));
        route
            .get("/reports", reports::index)
            .middleware(require_module(Module::Reports));
        route
            .get("/reports/activity", crate::http::handlers::analytics::index)
            .middleware(require_module(Module::Reports));
    });

    route.fallback(async || laravel::abort(404));
}
