# Smart ERP

## First sign-in · الدخول لأول مرة

| Login | Default value |
| --- | --- |
| Email · البريد الإلكتروني | `admin@example.test` |
| Password · كلمة المرور | `admin` |
| Role · الصلاحية | Administrator · مدير النظام |

على قاعدة جديدة، شغّل `cargo run -- migrate --seed` ثم افتح `/login` واستخدم البيانات أعلاه مباشرة. لا تحتاج إلى تسجيل حساب جديد. كلمة المرور عامة، فغيّرها قبل إتاحة النظام للآخرين أو إدخال بيانات حقيقية.

For a fresh PostgreSQL database, configure `DATABASE_URL` in `.env` and run the installation with the default seeders.

```sh
cargo run -- migrate --seed
```

Sign in at `/login` with the account above. The default seed creates the administrator and loads the Oman chart of accounts. Windows company initialization (`-Initialize`) creates the same administrator automatically.

If you already ran migrations on an empty database, run `cargo run -- db:seed initial_admin` to create only the administrator. This seeder skips any database with users, preserving their passwords and roles. Use plain `migrate` for upgrades to avoid restoring the standard chart over customized accounts.

**The default credentials are public.** Replace them before exposing a deployment or entering real data. You can create your own administrator in **Users & permissions** (`/admin`), verify the new login, then disable the default account.

<p align="center"><a href="https://laravel.com" target="_blank"><img src="https://raw.githubusercontent.com/laravel/art/master/logo-lockup/5%20SVG/2%20CMYK/1%20Full%20Color/laravel-logolockup-cmyk-red.svg" width="400" alt="Laravel Logo"></a></p>

## Automatic deployment

A push to `main` publishes [Smart ERP](https://erp.omanskylight.com) after the [CI workflow](.github/workflows/ci.yml) passes. Other branches and pull requests run checks only. To redeploy the current revision, run **Actions → CI → Run workflow** on `main`. Check the **Deploy Smart ERP** job for the active commit and database backup.

GitHub builds the Linux binary and web assets. Only the deploy job uses the `production` environment, restricted to the `main` branch. Its SSH key can invoke only the installed [deployment helper](ops/deploy.py). Changes to the helper require a separate administrator review and installation on the server.

After installing a new helper, record the first field of `sha256sum /usr/local/sbin/smart-erp-deploy` in the GitHub `production` environment variable `ERP_DEPLOY_HELPER_SHA256`. CI compares this recorded digest with the helper in the exact commit before opening SSH. Ordinary application pushes need no manual step. After activation, CI checks the public health and login pages and verifies that a guest visiting `/two-factor-challenge` is redirected to `/login`.

Each deployment backs up PostgreSQL, checks the dump catalog, stops the web and queue services, runs pending migrations without reseeding, switches the release and restarts the web and queue services. Secrets and uploaded files stay outside the release. The server retains ten deployment backups and five managed releases, plus the initial installation. These backups are on the same server.

Before deploying [Laravel Rust 0.7](https://github.com/laravel/rust-framework/blob/v0.7.0/docs/upgrade.md#v0-7-0), check the service environment, including `/etc/smart-erp/production.env`.

- The current workflow packages `public/build` with the application. Leave `ASSET_URL` unset to serve those assets locally. For a CDN, set the same URL during the Vite build and at runtime, upload `public/build` to the CDN under `/build`, allow cross-origin requests from the app and keep the manifest on the server.
- The default queue uses PostgreSQL. If you use SQS, `SQS_REGION` now overrides `AWS_DEFAULT_REGION`.

**Before publishing migration 000023**, have the server administrator install the updated helper. It stops both services before migration and leaves them stopped if migration, startup or local health checks fail. Fix the cause and deploy a compatible revision. The previous binary depends on retired authentication tables. Keep the database backup and its application key secure. A failed external check after successful activation requires investigation.

## ERP documentation

The [documentation index](docs/README.md) links to the implementation plans and the [decision on configurable operating policies](docs/architecture/operating-policies.md).

## ERP permissions

Administrators can open **Users & permissions** on the dashboard (`/admin`). New registrations remain pending until an administrator assigns a role. The access-control migration keeps existing department assignments. To promote a registered user on an existing installation, verify their identity and numeric user ID, then run the following command from the project directory.

```sh
cargo run -- user:role <user-id> admin
```

Replace `<user-id>` with the numeric ID. The CLI replaces all assignments with one built-in role, or `pending` to revoke access. It does not reactivate disabled accounts. Use the administration page for multiple roles, activation, and custom permissions. The activity log records changes made here and through the CLI. The last active administrator cannot be demoted or disabled.

Permissions from all assigned roles are combined. Granting a write operation also grants view access. Approval controls journal posting and order state changes. Inventory updates include manual movements. Combined reports expose business totals across departments; payroll and inventory valuation require `reports.payroll` and `reports.costs` respectively. The administrator role is fixed; the other built-in roles can be edited. Only unassigned custom roles can be deleted.

Company settings (`/admin/settings`) use OMR with three decimal places. For disabled taxes, leave the flat rate empty and keep line taxes off. `accounting.periods` grants access to fiscal period controls only; company settings, branches and default accounts require an administrator. Periods are open by default. Before any posted journals or fiscal periods, an administrator can select the first fiscal month and require explicit opening. Closing a fiscal year blocks journal posting in all twelve months. Reopening it preserves individual month closures. See [the implementation tracker](docs/plans/ERP_ROADMAP.md).

### Operating policies

At `/admin/settings/policies`, choose a policy, scope, effective date and reason. An explicit customer or supplier setting takes precedence over the company setting for the available overrides. Restore inheritance to resume the company policy. Zero remains an explicit value. Approved orders retain their commercial terms. The current credit limit is checked under a customer lock at confirmation and checked again when invoicing under receivables-only rules.

Month closing defaults to manual. For scheduled closing, run Laravel’s `schedule:run` every minute. The hourly `finance:close-month` command checks the previous month on the first day in Muscat, using the manual reconciliation and pending journal checks. It skips closed periods and previously closed months reopened by an operator. If checks still fail at the end of the day, resolve them and close manually.

### Stock control

Use `/inventory` to add warehouses to existing branches. The first warehouse receives the current balance during migration. Do not replay old movements. Compare each item with its warehouse balances by running `backup-local.ps1 -TestMigrationBinary <path>` in a separate PowerShell process before upgrading.

Choose the smallest base unit used in orders. A movement of 0.125 kg converts exactly to 125 g when the alternate unit contains 1,000 base units. Enter each serial on a separate line. A batch keeps the same expiry date across warehouses. Expired batches cannot be reserved or sold.

By default, confirming a sale reserves stock at the selected location. Warehouse policies also support timed holds and allocation at dispatch. Cancelling releases it. Enter allocated freight and duties on each purchase line before approval. Receipts update the company-wide moving average; transfers leave it unchanged. `inventory.update` allows transfers and count submissions. `inventory.approve` authorizes adjustments. Recount if the balance changes before approval.

### Quotes, orders and billing

Create a draft order and add lines. Save a quotation on a sales draft, or record a request and competing supplier bids on a purchase draft. Once proposals exist, use the acceptance button on the selected quotation or bid. The system checks that the lines still match the snapshot and keeps the original line IDs. Accepting a bid copies that supplier and its prices to the order.

Enter items directly on the order. On approval, use **Invoice selected lines** to bill multiple quantities together. Set a line to zero to skip it. Vendor invoice references must be unique per supplier. The issue date uses Muscat time and payment days default to the party's terms. Billing can precede or follow execution by default. Policies can instead require prior invoicing or prior delivery or receipt. Use the original invoice line for a credit/debit note and the original movement for a physical return. Each historical invoice keeps its ID. Warehouse reports apportion a grouped balance by line value after notes.

### VAT review

Use `/accounting/taxes` to define dated codes, review missing item defaults and maintain party substitutions. `accounting.taxes` controls changes. Assign sales and purchase descriptions, supplier codes and separate tax defaults on the inventory form. `sales.tax_override` and `purchases.tax_override` allow changes with a recorded reason. Keep the legacy rate empty in detailed mode. Check finance approval before enabling line taxes or posting.

`/accounting/vat` uses the tax point date. Review and closed periods block invoices and notes. Grant `accounting.prepare_vat`, `accounting.review_vat`, `accounting.close_vat` and `accounting.reopen_vat` separately. A different user must review the preparer's submission. Unclassified history blocks submission. Return boxes are configurable and exports are for internal review. Import billing is blocked. See [acceptance tests and finance decisions](docs/plans/ERP_ROADMAP.md#vat).

### Checking a trade upgrade

Run these from the application directory in Windows PowerShell with a current debug binary. The historical comparison requires a trusted local backup taken after payroll and before migration 000021, containing the original administrator (ID 2), an inventory item and an account. The script adds its example documents to a temporary restore, compares the invoice balance, allocation, note, return and journal lines across the upgrade and drops the restore. The browser run uses a separate disposable company, local Chrome and PostgreSQL 18. Keep port 8098 free.

```powershell
cargo test --locked --test line_taxes
npm.cmd run build
powershell -NoProfile -File tests/legacy-invoices.ps1 -Binary $binary -Dump $preUpgradeDump
powershell -NoProfile -File tests/company-isolation.ps1 -Browser -Binary $binary
powershell -NoProfile -File tests/company-isolation.ps1 -Suite races -Binary $binary
powershell -NoProfile -File tests/company-isolation.ps1 -Suite finance -Binary $binary
```

Set `$binary` to the absolute path of `smart-erp.exe` and `$preUpgradeDump` to the dump file. The migration comparison checks historical data preservation; the browser journey also verifies the exported VAT worksheet, 100-line invoice pagination and concurrent changes from different sessions.

Each browser suite provisions its own temporary database. The races suite exercises concurrent operations. The finance suite activates posting, creates vouchers and checks allocation suggestions.

Credit warnings initially count approved orders and invoices less notes, plus the current draft. Reconcile historical receivables before relying on them for credit decisions. Inventory receipts use the order cost and allocated expenses. Document any supplier invoice price difference for financial review. Invoice language is fixed at issue. The default follows the interface language.

### Finance review and treasury

`/accounting/treasury` displays billing balances and overdue days. The treasury migration leaves `company_settings.posting_from` null. At `/admin/settings`, one administrator prepares a dated reconciliation with evidence, a recovery owner and an optional opening journal. A second administrator verifies it the same Muscat day. Approval posts the selected opening journal and activates posting once. A changed snapshot requires fresh review. Both administrators must reconcile and acknowledge payslips already issued without posting. Those historical runs remain outside the payment workflow. While pending, the server rejects new treasury vouchers and no inventory or invoice event creates a journal. Existing manual journal controls continue to work.

The integration tests in `tests/treasury.rs` use isolated accounts. They are not opening entries for the local company. Before a cutover, finance must reconcile the general ledger and the opening balances, verify each mapping, decide how to account for outstanding orders and invoices, and approve the date. Changing the date alone does not reconcile or backfill history.

Movement, invoice and payroll accrual policies can create linked drafts requiring posting by accounting or an independent approver. Clear pending journals before paying or closing. Payment suggestions can prioritize the oldest due or issue date. Check allocations and the unallocated remainder before saving. Bank statement search filters by account, signed amount, reference and a date window. Confirm the match manually.

Additional banks and cash accounts can be mapped to distinct asset accounts in company settings. A bank match requires a unique reference within that bank and a signed amount. Bank transfers are matched on each side independently. Advances remain unallocated on the party account until assigned. Reversing an unmatched voucher releases its allocations and retains the original journal.

### Access controls

Laravel Rust handles password checks, two-factor challenges, recovery codes and signing out other devices. Keep `APP_KEY` stable across deployments and use shared session and cache stores. Check trusted proxy settings so the built-in login limit (five attempts per minute per login and client network) sees the correct client. The challenge has a separate limit.

If migration 000023 is still pending, confirm that enrolled users still have their authenticator apps. This migration transfers their encrypted keys and last accepted time steps to `users.two_factor` and drops the two old tables. The old recovery codes expire because only their hashes were stored. After signing in with the existing app, open `/security`, enter the current password and a fresh app code, then select **Regenerate recovery codes**. Save the eight single-use codes offline when shown.

For a new enrollment, scan the QR code or enter the manual key on `/security` and confirm a fresh code. Confirmation invalidates other sessions. Protected logins require a challenge at `/two-factor-challenge` and skip persistent sign-in.

At `/work`, administrators can set approval limits and assign individual warehouses by branch. A scoped member can only read the work list within their role and assigned warehouses. Clearing every warehouse restores the role's company-wide access. Recheck approver coverage after changing user roles or warehouse assignments. With limits enabled, a legacy document without an identifiable author is blocked at or above the threshold.

### Reporting

`/reports` is an all-time summary. `/reports/activity` compares the selected Muscat calendar dates with an equal number of immediately preceding days or the corresponding prior-year period. It uses order prices for physical deliveries and returns, and mapped sales and cost journals for posted profit. Vouchers have no location, so selecting a branch or a warehouse excludes cash figures. A party filter excludes stock-wide statistics. Aging uses today's open invoices. Turnover uses net units sold divided by mean opening and closing units reconstructed from current quantities and recorded movements. Avoid periods before reliable movement history.

Excel and print previews use the same filters and permissions with a 50,000-row limit. The audit event records preparation, not whether the user saved the file. PDF output uses the browser print dialog.

### People and payroll

From Employees, open `/employees/payroll`. A member with `employees.update` can maintain one current contract per employee and a daily record with the shift, attendance, total minutes including overtime, and leave. Renewing a contract archives the expired term. Shifts can span midnight. Leave defaults to full days and can use half-days or hours. Only an administrator can link a login to an employee. Set that link before saving a payroll line. A private slip retains the intended recipient recorded at approval.

`employees.payroll` permits preparing the monthly figures and `employees.approve` permits reviewing, returning to draft and approving. These permissions expose all payroll lines. `/payslips` only shows the signed-in recipient's issued slips. Basic pay is prefilled from the employee record. Enter approved allowances, overtime pay, end-of-service benefit, deductions, advance recovery and withholding manually. In attendance mode the system calculates basic pay and overtime from recorded minutes and hourly rates. Mixed mode calculates only overtime. No statutory rates are assumed.

While posting is disabled, approval issues slips only. It cannot be used to pay or automatically backfill historical months. In a finance-approved instance, approval accrues payroll on the selected date in the month. Gross pay less deductions debits wages; net pay, advance recovery and withholding credit their respective accounts. Recording payment also requires `accounting.approve` and debits payroll payable against the selected bank or cash account. Each full or partial payment records a voucher. No bank is contacted. Payroll vouchers cannot be reversed independently from treasury.

The isolated browser test runs with Chrome and `playwright-core` using `powershell -NoProfile -ExecutionPolicy Bypass -File tests/company-isolation.ps1 -Browser -Binary <absolute-path-to-exe>` after building frontend assets. It creates a temporary local company, signs in with the seeded administrator and removes its database and login after the test.

### Independent local companies (Windows)

Run one instance per company. Each uses its own PostgreSQL database, login, application key, storage directory, session cookie and port. No company selector is accepted from the browser. For production use separate restricted service accounts and hosts; never use a PostgreSQL superuser for a company service.

1. Build the frontend and Rust application. Provision an empty local database `erp_<code>` owned by a dedicated unprivileged login of the same name, with no memberships or permissions on other company tables. Use a lowercase code such as `muscat`.
2. Supply its URL as `ERP_COMPANY_DATABASE_URL` using a secret manager. Include the explicit local port and URL-encode the credentials. Start a fresh PowerShell process for each invocation.
3. Run `powershell -File .\company-instance.ps1 -Code muscat -Port 8021 -Initialize` once. Back up the generated `.env` key in `%LOCALAPPDATA%\ERP-companies\muscat` separately from data backups.
4. Run the same command without `-Initialize` to migrate and serve the company. Back up the dedicated database and attachment directory before upgrades. The existing `backup-local.ps1` reads the main project's `.env` only.

The isolation test `tests/company-isolation.ps1 -Binary <path>` creates and removes a temporary PostgreSQL login and database. It checks that the new installation has only the initial administrator, no inventory and no journal entries, and that its login cannot read the original users or journals.

| Role | Default access |
| --- | --- |
| `pending` | Dashboard without business data |
| `admin` | All modules, including the combined report with payroll |
| `accounting` | Chart of accounts, journals, attachments, posting, financial reports |
| `hr` | Employees and salaries |
| `inventory` | Items and manual stock movements |
| `sales` | Sales orders including fulfillment, shared entities |
| `purchases` | Purchase orders including receipt, shared entities |

Sales and purchasing share the entity directory and can select inventory items within their orders. They cannot record manual stock movements. After item creation, quantity changes require a stock movement or an order operation.

## About Laravel

Laravel for Rust is a full-stack web framework built for ambitious applications. We believe building software should be a productive, rewarding experience from day one. Laravel gives you everything you need out of the box by handling the foundational pieces of modern web development, such as:

- [Simple, fast routing engine](https://laravel.com/rust/docs/routing).
- Modern frontends in React or Vue with [Inertia](https://laravel.com/rust/docs/inertia).
- Expressive [request validation](https://laravel.com/rust/docs/validation).
- Multiple back-ends for [session](https://laravel.com/rust/docs/session) and [cache](https://laravel.com/rust/docs/cache) storage.
- Expressive, intuitive [database ORM](https://laravel.com/rust/docs/models).
- Database agnostic [schema migrations](https://laravel.com/rust/docs/migrations).
- [Robust background job processing](https://laravel.com/rust/docs/queues).
- [Concurrent task management](https://laravel.com/rust/docs/tasks).
- [Durable, fault-tolerant workflows](https://laravel.com/rust/docs/workflows).
- [Real-time event broadcasting](https://laravel.com/rust/docs/broadcasting).

Laravel is accessible, powerful, and provides tools required for large, robust applications.

## Learning Laravel

Laravel for Rust has extensive and thorough [documentation](https://laravel.com/rust/docs), making it a breeze to get started with the framework. If you're new to Laravel for Rust, start with the [installation guide](https://laravel.com/rust/docs/installation).

## Contributing

We welcome bug reports and feature ideas as [issues](https://github.com/laravel/rust/issues). This repository doesn't accept pull requests from outside contributors. Instead, once the Laravel team approves an issue, an agent makes the change and opens the pull request. To learn what makes a good issue and what happens after you open one, check out the [contribution guide](CONTRIBUTING.md).

## Code of Conduct

In order to ensure that the Laravel community is welcoming to all, please review and abide by the [Code of Conduct](https://laravel.com/docs/contributions#code-of-conduct).

## Security Vulnerabilities

Please review [our security policy](https://github.com/laravel/rust/security/policy) on how to report security vulnerabilities.

## License

Laravel for Rust is open-sourced software licensed under the [MIT license](https://opensource.org/licenses/MIT).
