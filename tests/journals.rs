use app::models::{Account, JournalEntry, JournalEntryLine, User};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn account(kind: &str) -> laravel::Result<String> {
    Ok(create!(Account {
        code: kind,
        name: kind,
        kind
    })
    .await?
    .id
    .to_string())
}

fn form<'a>(debit: &'a str, credit: &'a str, amount: &'a str, date: &'a str) -> Vec<(&'static str, &'a str)> {
    vec![
        ("entry_date", date),
        ("description", "Journal"),
        ("reference", "INV-1"),
        ("cost_center", "Muscat"),
        ("lines[0][account_id]", debit),
        ("lines[0][debit]", amount),
        ("lines[0][credit]", ""),
        ("lines[1][account_id]", credit),
        ("lines[1][credit]", amount),
        ("revision", "1"),
    ]
}

async fn draft() -> laravel::Result<JournalEntry> {
    JournalEntry::query()
        .filter(JournalEntry::status.eq("draft"))
        .first_or_fail()
        .await
}

#[laravel::test]
async fn period_closure_and_reopening_are_authorized_and_audited(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let staff = User::factory().with_role("accounting").create().await?;
    let cash = account("asset").await?;
    let sales = account("revenue").await?;
    let url = "/admin/settings/periods";
    let close = [
        ("year", "2026"),
        ("month", "2"),
        ("action", "close"),
        ("reason", "Closing"),
    ];
    app.post(url).acting_as(&staff).form(close).await.assert_status(403);
    app.post(url)
        .acting_as(&admin)
        .form(close)
        .await
        .assert_redirect_to("/admin/settings");
    app.post("/accounting/entries")
        .acting_as(&staff)
        .form(form(&cash, &sales, "5.123", "2026-02-02"))
        .await
        .assert_valid(&["lines"]);
    let entry = draft().await?;
    let post = format!("/accounting/entries/{}/post", entry.id);
    app.post(&post)
        .acting_as(&staff)
        .form([("revision", "1")])
        .await
        .assert_invalid(&["status"]);
    app.assert_database_has("journal_entries", json!({"id":entry.id,"status":"draft"}))
        .await;
    for (month, action) in [("0", "close"), ("0", "reopen"), ("2", "reopen")] {
        app.post(url)
            .acting_as(&admin)
            .form([
                ("year", "2026"),
                ("month", month),
                ("action", action),
                ("reason", "Review"),
            ])
            .await
            .assert_redirect_to("/admin/settings");
        if month == "0" {
            app.post(&post)
                .acting_as(&staff)
                .form([("revision", "1")])
                .await
                .assert_invalid(&["status"]);
        }
    }
    app.post(&post)
        .acting_as(&staff)
        .form([("revision", "1")])
        .await
        .assert_redirect_to(format!("/accounting/entries/{}", entry.id));
    app.assert_database_has("access_events", json!({"action":"period.changed","target":"2026-02"}))
        .await;
    app.assert_database_has(
        "access_events",
        json!({"action":"journal.posted","target":format!("journal:{}",entry.id)}),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn settings_keep_tax_optional_and_validate_the_default_accounts(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let other = User::factory().with_role("sales").create().await?;
    let cash = account("asset").await?;
    app.get("/admin/settings").acting_as(&other).await.assert_status(403);
    app.get("/admin/settings")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("company.currency", "OMR")
        .equals("company.tax_rate", json!(null));
    app.put("/admin/settings")
        .acting_as(&admin)
        .form([("name", "Company"), ("tax_number", "OM123"), ("tax_rate", "5.125")])
        .await
        .assert_redirect_to("/admin/settings");
    app.post("/admin/settings/branches")
        .acting_as(&admin)
        .form([("name", "Muscat")])
        .await
        .assert_redirect_to("/admin/settings");
    app.post("/admin/settings/branches")
        .acting_as(&admin)
        .form([("name", "Muscat")])
        .await
        .assert_invalid(&["name"]);
    app.post("/admin/settings/accounts")
        .acting_as(&admin)
        .form([("purpose", "sales"), ("account_id", &cash)])
        .await
        .assert_invalid(&["account_id"]);
    app.post("/admin/settings/accounts")
        .acting_as(&admin)
        .form([("purpose", "cash"), ("account_id", &cash)])
        .await
        .assert_redirect_to("/admin/settings");
    app.get("/admin/settings")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("company.tax_rate", "5.125")
        .has_count("branches", 2)
        .has_count("mappings", 1);
    app.put("/admin/settings")
        .acting_as(&admin)
        .form([("name", "Company"), ("tax_number", ""), ("tax_rate", "")])
        .await
        .assert_redirect_to("/admin/settings");
    app.get("/admin/settings")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("company.tax_rate", json!(null));
    Ok(())
}

#[laravel::test]
async fn journal_pages_keep_the_full_count_and_order_by_id_within_a_date(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("accounting").create().await?;
    let mut ids = Vec::new();
    for _ in 0..51 {
        let entry = create!(JournalEntry {
            description: "Draft",
            entry_date: "2026-01-01".parse::<laravel::time::civil::Date>().unwrap()
        })
        .await?;
        ids.push(entry.id);
    }
    app.get("/accounting")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("pages", 2)
        .equals("summary.entries", 51)
        .has_count("entries", 50)
        .equals("entries.0.id", ids[50]);
    app.get("/accounting?page=2")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("page", 2)
        .equals("summary.entries", 51)
        .has_count("entries", 1)
        .equals("entries.0.id", ids[0]);
    Ok(())
}

#[laravel::test]
async fn ledger_carries_balance_across_pages_and_keeps_period_totals(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("accounting").create().await?;
    let cash = account("asset").await?.parse::<u64>().unwrap();
    let revenue = account("revenue").await?.parse::<u64>().unwrap();
    for (date, count) in [
        ("2025-12-31", 1),
        ("2026-01-01", 50),
        ("2026-01-02", 50),
        ("2026-01-03", 1),
    ] {
        let journal = create!(JournalEntry {
            description: "Receipt",
            status: "posted",
            entry_date: date.parse::<laravel::time::civil::Date>().unwrap()
        })
        .await?;
        for _ in 0..count {
            for (account_id, debit, credit) in [(cash, 1, 0), (revenue, 0, 1)] {
                create!(JournalEntryLine {
                    journal_entry_id: journal.id,
                    account_id,
                    debit: laravel::numeric::Decimal::from(debit),
                    credit: laravel::numeric::Decimal::from(credit)
                })
                .await?;
            }
        }
    }
    let url = format!("/reports/financial?from=2026-01-01&account={cash}");
    app.get(&url)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_more", true)
        .has_count("rows.0.ledger", 100)
        .has_count("rows.1.ledger", 0);
    app.get(format!("{url}&page=2"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("has_more", false)
        .has_count("rows.0.ledger", 1)
        .equals("rows.0.ledger.0.balance", "102.000")
        .equals("totals.credit", "101.000");
    Ok(())
}

#[laravel::test]
async fn rejects_invalid_journal_lines(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("accounting").create().await?;
    let a = account("asset").await?;
    let b = account("equity").await?;
    for (index, value, error) in [
        (5, "1.001", "lines"),
        (5, "0", "lines.0.debit"),
        (5, "-1", "lines.0.debit"),
        (6, "1", "lines.0.debit"),
        (5, "0.0001", "lines.0.debit"),
        (4, "99999999", "lines.0.account_id"),
    ] {
        let mut data = form(&a, &b, "1", "2026-01-01");
        data[index].1 = value;
        app.post("/accounting/entries")
            .acting_as(&user)
            .form(data)
            .await
            .assert_invalid(&[error]);
    }
    app.assert_database_empty("journal_entries").await;
    Ok(())
}

#[laravel::test]
async fn drafts_can_be_replaced_or_deleted_with_private_files(app: Application) -> laravel::Result<()> {
    let disk = laravel::storage::fake("local")?;
    let user = User::factory().with_role("accounting").create().await?;
    let a = account("asset").await?;
    let b = account("equity").await?;
    let data = form(&a, &b, "1.001", "2026-01-01");
    app.post("/accounting/entries")
        .acting_as(&user)
        .attach("attachment", Attachment::fake("bad.pdf", 2))
        .form(data.clone())
        .await
        .assert_invalid(&["attachment"]);
    app.post("/accounting/entries")
        .acting_as(&user)
        .attach("attachment", Attachment::fake_image("receipt.png", 30, 20))
        .form(data)
        .await
        .assert_redirect()
        .assert_valid(&["attachment", "lines"]);
    let entry = draft().await?;
    let path = entry.attachment.as_deref().unwrap();
    disk.assert_exists(path).await;
    let url = format!("/accounting/entries/{}", entry.id);
    app.get(format!("{url}/attachment")).await.assert_redirect_to("/login");
    app.get(format!("{url}/attachment"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_download(&format!("JV-{:04}.png", entry.id));
    app.put(&url)
        .acting_as(&user)
        .form(form(&a, &b, "2.005", "2026-01-02"))
        .await
        .assert_redirect_to(&url);
    app.post(format!("{url}/post"))
        .acting_as(&user)
        .form([("revision", "1")])
        .await
        .assert_invalid(&["revision"]);
    app.put(&url)
        .acting_as(&user)
        .form(form(&a, &b, "3.000", "2026-01-02"))
        .await
        .assert_invalid(&["revision"]);
    assert_eq!(draft().await?.revision, 2);
    app.get(&url)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("review", true)
        .equals("entry.reference", "INV-1")
        .equals("entry.cost_center", "Muscat")
        .equals("lines.0.debit", "2.005")
        .has_count("lines", 2);
    disk.assert_exists(path).await;
    app.delete(&url)
        .acting_as(&user)
        .await
        .assert_redirect_to("/accounting");
    app.assert_database_empty("journal_entry_lines").await;
    disk.assert_missing(path).await;
    Ok(())
}

#[laravel::test]
async fn posting_locks_the_journal_and_reconciles_period_reports(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("accounting").create().await?;
    let cash = account("asset").await?;
    let revenue = account("revenue").await?;
    let expense = account("expense").await?;
    let liability = account("liability").await?;
    app.get("/reports/financial?from=&to=&cost_center=")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("rows", 0);
    for (debit, credit, amount, date) in [
        (&cash, &revenue, "100", "2025-12-31"),
        (&cash, &revenue, "50.001", "2026-01-03"),
        (&expense, &cash, "10", "2026-01-04"),
        (&cash, &liability, "20", "2026-02-01"),
    ] {
        let mut data = form(debit, credit, amount, date);
        if date == "2026-01-03" {
            data[8].1 = "45.001";
            data.extend([("lines[2][account_id]", liability.as_str()), ("lines[2][credit]", "5")]);
        }
        app.post("/accounting/entries")
            .acting_as(&user)
            .form(data.clone())
            .await
            .assert_valid(&["lines"]);
        let entry = draft().await?;
        let url = format!("/accounting/entries/{}", entry.id);
        if date == "2025-12-31" {
            app.get("/reports/financial")
                .acting_as(&user)
                .await
                .assert_ok()
                .assert_inertia()
                .has_count("rows", 0);
            app.get("/accounting")
                .acting_as(&user)
                .await
                .assert_inertia()
                .equals("summary.total_debit", "0");
        }
        app.post(format!("{url}/post"))
            .acting_as(&user)
            .form([("revision", "1")])
            .await
            .assert_redirect_to(&url);
        app.post(format!("{url}/post"))
            .acting_as(&user)
            .form([("revision", "1")])
            .await
            .assert_invalid(&["status"]);
        app.put(&url)
            .acting_as(&user)
            .form(data)
            .await
            .assert_invalid(&["status"]);
        app.delete(&url).acting_as(&user).await.assert_invalid(&["status"]);
    }
    app.delete(format!("/accounting/accounts/{cash}"))
        .acting_as(&user)
        .await
        .assert_invalid(&["account"]);
    app.get("/reports/financial?from=2026-01-01&to=2026-01-31&cost_center=Muscat")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Reports/Financial")
        .equals("rows.0.opening", "100.000")
        .has_count("rows.0.ledger", 2)
        .equals("rows.0.ledger.0.balance", "150.001")
        .equals("rows.0.closing", "140.001")
        .equals("totals.debit", "60.001")
        .equals("totals.credit", "60.001")
        .equals("totals.closing_debit", "150.001")
        .equals("totals.closing_credit", "150.001")
        .equals("totals.assets", "140.001")
        .equals("totals.liabilities", "5.000")
        .equals("totals.prior_result", "100.000")
        .equals("totals.profit", "35.001")
        .equals("totals.liabilities_and_equity", "140.001");
    app.get("/reports/financial?cost_center=Other")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("rows", 0);
    Ok(())
}
