use std::collections::HashMap;

use app::models::{Account, User};
use app::seeders;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn oman_chart_seeder_builds_and_restores_the_hierarchy(app: Application) -> laravel::Result<()> {
    app.seed(seeders::oman_chart_of_accounts).await;

    app.assert_database_count("accounts", 177).await;

    let accounts = Account::query().order_by(Account::code.asc()).get().await?;
    let by_code: HashMap<&str, &Account> = accounts
        .iter()
        .map(|account| (account.code.as_str(), account))
        .collect();

    for (code, name, name_en, kind) in [
        ("1", "الأصول", "Assets", "asset"),
        ("2", "الالتزامات", "Liabilities", "liability"),
        ("3", "حقوق الملكية", "Equity", "equity"),
        ("4", "الإيرادات", "Revenue", "revenue"),
        ("5", "المصروفات", "Expenses", "expense"),
    ] {
        let root = by_code.get(code).unwrap_or_else(|| panic!("missing root {code}"));
        assert_eq!(root.name, name);
        assert_eq!(root.name_en.as_deref(), Some(name_en));
        assert_eq!(root.kind, kind);
        assert!(root.is_group);
        assert_eq!(root.parent_id, None);
    }

    let expected_links = [
        ("1000", "Cash and cash equivalents", "asset", true, Some("1")),
        ("100001", "Cash at Bank", "asset", false, Some("1000")),
        ("100002", "Cash on Hand", "asset", false, Some("1000")),
        ("100201", "Accounts Receivable", "asset", false, Some("1002")),
        ("200901", "VAT Input", "liability", false, Some("2009")),
        ("300100", "Retained Earnings", "equity", false, Some("3000")),
        ("400101", "Sales Account", "revenue", false, Some("4001")),
        (
            "500101",
            "Cost of Goods Sold in Trading",
            "expense",
            false,
            Some("5001"),
        ),
        ("500651", "Income Tax Expense", "expense", false, Some("50065")),
        (
            "500851",
            "Depreciation on Right of use Asset (IFRS 16)",
            "expense",
            false,
            Some("50085"),
        ),
    ];

    for (code, name_en, kind, is_group, parent_code) in expected_links {
        let account = by_code.get(code).unwrap_or_else(|| panic!("missing account {code}"));
        assert_eq!(account.name_en.as_deref(), Some(name_en));
        assert_eq!(account.kind, kind);
        assert_eq!(account.is_group, is_group);
        let expected_parent = parent_code.map(|parent| by_code.get(parent).expect("parent exists").id);
        assert_eq!(account.parent_id, expected_parent);
    }

    let mut group_count = 0;
    let mut posting_count = 0;

    for account in &accounts {
        assert!(
            account.name_en.as_deref().is_some_and(|name| !name.is_empty()),
            "missing English name for {}",
            account.code
        );

        if account.is_group {
            group_count += 1;
        } else {
            posting_count += 1;
        }

        if matches!(account.code.as_str(), "1" | "2" | "3" | "4" | "5") {
            continue;
        }

        let parent_id = account
            .parent_id
            .unwrap_or_else(|| panic!("account {} must have a parent", account.code));
        let parent = accounts
            .iter()
            .find(|candidate| candidate.id == parent_id)
            .unwrap_or_else(|| panic!("parent of {} exists", account.code));

        assert!(parent.is_group, "parent of {} must be a group account", account.code);
        assert_eq!(parent.kind, account.kind, "kind matches parent for {}", account.code);
        assert!(
            parent.code.as_str() < account.code.as_str(),
            "parent code sorts before {}",
            account.code
        );
    }

    assert_eq!(group_count, 36);
    assert_eq!(posting_count, 141);

    let bank = *by_code.get("100001").expect("bank account exists");
    let bank_id = bank.id;
    let bank_parent = bank.parent_id;
    let mut changed = Account::find_or_fail(bank_id).await?;
    update!(changed {
        name: "Changed",
        name_en: Option::<String>::None,
        parent_id: Option::<u64>::None
    })
    .await?;
    assert_eq!(changed.name, "Changed");
    assert_eq!(changed.name_en, None);
    assert_eq!(changed.parent_id, None);

    create!(Account {
        code: "999999",
        name: "حساب مخصص",
        kind: "asset",
    })
    .await?;

    // `app.seed` runs a seeder once per test, so call it directly to check that
    // running it again restores seeded rows without duplicating them.
    seeders::oman_chart_of_accounts().await?;

    app.assert_database_count("accounts", 178).await;

    let restored = Account::find_or_fail(bank_id).await?;
    assert_eq!(restored.name, "النقدية لدى البنوك");
    assert_eq!(restored.name_en.as_deref(), Some("Cash at Bank"));
    assert_eq!(restored.parent_id, bank_parent);
    assert!(!restored.is_group);

    let custom = Account::first_where(Account::code.eq("999999"))
        .await?
        .expect("custom account is kept");
    assert_eq!(custom.name, "حساب مخصص");

    Ok(())
}

#[laravel::test]
async fn default_database_seeder_includes_the_chart_and_can_run_twice(app: Application) -> laravel::Result<()> {
    seeders::database().await?;
    seeders::database().await?;

    app.assert_database_count("accounts", 177).await;
    app.assert_database_count("users", 1).await;

    let user = User::first_where(User::email.eq("admin@example.test"))
        .await?
        .expect("initial administrator is seeded");
    assert_eq!(user.name, "Admin");
    assert!(user.is_admin());

    Ok(())
}

#[laravel::test]
async fn group_accounts_guard_posting_deletion_and_roll_up_balances(app: Application) -> laravel::Result<()> {
    app.seed(seeders::oman_chart_of_accounts).await;
    let user = User::factory().with_role("accounting").create().await?;

    let accounts = Account::query().order_by(Account::code.asc()).get().await?;
    let by_code: HashMap<&str, &Account> = accounts
        .iter()
        .map(|account| (account.code.as_str(), account))
        .collect();
    let assets = *by_code.get("1").expect("assets root exists");
    let cash_group = *by_code.get("1000").expect("cash group exists");
    let bank = *by_code.get("100001").expect("bank account exists");
    let assets_id = assets.id.to_string();
    let cash_group_id = cash_group.id.to_string();
    let bank_id = bank.id.to_string();

    app.get("/accounting/entries/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Accounting/EntryForm")
        .has_count("accounts", 141)
        .equals("accounts.0.code", "100001")
        .equals("accounts.0.name_en", "Cash at Bank")
        .equals("accounts.0.is_group", false);

    let revenue = by_code["400101"].id.to_string();
    for (account, amount, side) in [
        (&cash_group_id, "100", "debit"),
        (&bank_id, "100", "debit"),
        (&bank_id, "25", "credit"),
    ] {
        let response = app
            .post("/accounting/entries")
            .acting_as(&user)
            .from("/accounting/entries/create")
            .form([
                ("description", "Sale"),
                ("entry_date", "2026-12-26"),
                ("lines[0][account_id]", account.as_str()),
                ("lines[1][account_id]", revenue.as_str()),
                (
                    if side == "debit" {
                        "lines[0][debit]"
                    } else {
                        "lines[0][credit]"
                    },
                    amount,
                ),
                (
                    if side == "debit" {
                        "lines[1][credit]"
                    } else {
                        "lines[1][debit]"
                    },
                    amount,
                ),
            ])
            .await;
        if account == &cash_group_id {
            response.assert_invalid(&["lines.0.account_id"]);
            app.assert_database_count("journal_entries", 0).await;
        } else {
            let draft = app::models::JournalEntry::query()
                .filter(app::models::JournalEntry::status.eq("draft"))
                .first_or_fail()
                .await?;
            app.post(format!("/accounting/entries/{}/post", draft.id))
                .acting_as(&user)
                .form([("revision", draft.revision.to_string())])
                .await
                .assert_redirect();
        }
    }

    app.get("/accounting")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Accounting/Index")
        .has_count("accounts", 177)
        .equals("accounts.0.code", "1")
        .equals("accounts.0.is_group", true)
        .equals("accounts.0.balance", "75.000")
        .equals("accounts.1.code", "1000")
        .equals("accounts.1.is_group", true)
        .equals("accounts.1.name_en", "Cash and cash equivalents")
        .equals("accounts.1.balance", "75.000")
        .equals("accounts.2.code", "100001")
        .equals("accounts.2.parent_id", cash_group.id)
        .equals("accounts.2.is_group", false)
        .equals("accounts.2.balance", "75.000")
        .equals("accounts.3.code", "100002")
        .equals("accounts.3.balance", "0")
        .has_count("entries", 2)
        .equals("summary.total_debit", "125.000")
        .equals("summary.total_credit", "125.000")
        .equals("summary.balance", "0.000")
        .equals("summary.accounts", 177)
        .equals("summary.entries", 2);

    let manager = User::factory().with_role("admin").create().await?;
    app.get("/reports")
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Reports/Index")
        .equals("totals.accounts", 141)
        .equals("totals.entries", 2)
        .equals("totals.total_debit", "125.000")
        .equals("totals.total_credit", "125.000")
        .equals("totals.net_balance", "0.000")
        .has_count("account_balances", 141)
        .equals("account_balances.0.code", "100001")
        .equals("account_balances.0.name_en", "Cash at Bank")
        .equals("account_balances.0.balance", "75.000")
        .equals("account_balances.1.code", "100002")
        .equals("account_balances.1.balance", "0");

    app.delete(format!("/accounting/accounts/{}", cash_group.id))
        .acting_as(&user)
        .from("/accounting")
        .await
        .assert_redirect_back_with_errors(&["account"])
        .assert_invalid_messages(&[("account", "لا يمكن حذف حساب له حسابات فرعية.")]);

    app.put(format!("/accounting/accounts/{}", cash_group.id))
        .acting_as(&user)
        .from(&format!("/accounting/accounts/{}/edit", cash_group.id))
        .form([
            ("code", "1000"),
            ("name", "النقدية وما يعادلها"),
            ("name_en", "Cash and cash equivalents"),
            ("kind", "asset"),
            ("parent_id", assets_id.as_str()),
        ])
        .await
        .assert_redirect_back_with_errors(&["is_group"])
        .assert_invalid_messages(&[("is_group", "لا يمكن تحويل حساب له حسابات فرعية إلى حساب قابل للترحيل.")]);

    app.put(format!("/accounting/accounts/{}", bank.id))
        .acting_as(&user)
        .from(&format!("/accounting/accounts/{}/edit", bank.id))
        .form([
            ("code", "100001"),
            ("name", bank.name.as_str()),
            ("name_en", "Cash at Bank"),
            ("kind", "asset"),
            ("parent_id", cash_group_id.as_str()),
            ("is_group", "on"),
        ])
        .await
        .assert_redirect_back_with_errors(&["is_group"])
        .assert_invalid_messages(&[("is_group", "لا يمكن تحويل حساب له قيود محاسبية إلى حساب مجموعة.")]);

    app.assert_database_has("accounts", json!({ "id": cash_group.id, "is_group": true }))
        .await;
    app.assert_database_has(
        "accounts",
        json!({ "id": bank.id, "is_group": false, "parent_id": cash_group.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn accounts_can_be_organized_into_a_validated_tree(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_role("accounting").create().await?;

    app.get("/accounting/accounts/create")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Apps/Accounting/AccountForm")
        .equals("account", json!(null))
        .equals("accounts", json!([]));

    app.post("/accounting/accounts")
        .acting_as(&user)
        .from("/accounting/accounts/create")
        .form([
            ("code", "9000"),
            ("name", "مجموعة تجريبية"),
            ("name_en", "Trial Group"),
            ("kind", "asset"),
            ("parent_id", ""),
            ("is_group", "on"),
        ])
        .await
        .assert_redirect_to("/accounting")
        .assert_session_has("status", "تم إنشاء الحساب بنجاح.");

    let group_a = Account::first_where(Account::code.eq("9000"))
        .await?
        .expect("group A exists");
    assert_eq!(group_a.name, "مجموعة تجريبية");
    assert_eq!(group_a.name_en.as_deref(), Some("Trial Group"));
    assert!(group_a.is_group);
    assert_eq!(group_a.parent_id, None);
    let group_a_id = group_a.id.to_string();

    app.post("/accounting/accounts")
        .acting_as(&user)
        .from("/accounting/accounts/create")
        .form([
            ("code", "900001"),
            ("name", "حساب فرعي"),
            ("name_en", ""),
            ("kind", "asset"),
            ("parent_id", group_a_id.as_str()),
        ])
        .await
        .assert_redirect_to("/accounting");

    let ledger = Account::first_where(Account::code.eq("900001"))
        .await?
        .expect("posting account exists");
    assert_eq!(ledger.name_en, None);
    assert_eq!(ledger.parent_id, Some(group_a.id));
    assert!(!ledger.is_group);
    let ledger_id = ledger.id.to_string();

    app.post("/accounting/accounts")
        .acting_as(&user)
        .from("/accounting/accounts/create")
        .form([
            ("code", "9001"),
            ("name", "مجموعة فرعية"),
            ("name_en", "Trial Subgroup"),
            ("kind", "asset"),
            ("parent_id", group_a_id.as_str()),
            ("is_group", "on"),
        ])
        .await
        .assert_redirect_to("/accounting");

    let group_b = Account::first_where(Account::code.eq("9001"))
        .await?
        .expect("group B exists");
    assert_eq!(group_b.parent_id, Some(group_a.id));
    assert!(group_b.is_group);
    let group_b_id = group_b.id.to_string();

    app.post("/accounting/accounts")
        .acting_as(&user)
        .from("/accounting/accounts/create")
        .form([
            ("code", "900002"),
            ("name", "حساب خاطئ"),
            ("kind", "asset"),
            ("parent_id", ledger_id.as_str()),
        ])
        .await
        .assert_redirect_back_with_errors(&["parent_id"])
        .assert_invalid_messages(&[("parent_id", "يجب أن يكون الحساب الأب حساب مجموعة.")]);
    assert!(Account::first_where(Account::code.eq("900002")).await?.is_none());

    app.put(format!("/accounting/accounts/{}", group_b.id))
        .acting_as(&user)
        .from(&format!("/accounting/accounts/{}/edit", group_b.id))
        .form([
            ("code", "9001"),
            ("name", "مجموعة فرعية"),
            ("kind", "asset"),
            ("parent_id", group_b_id.as_str()),
            ("is_group", "on"),
        ])
        .await
        .assert_redirect_back_with_errors(&["parent_id"])
        .assert_invalid_messages(&[("parent_id", "لا يمكن أن يكون الحساب أباً لنفسه.")]);

    app.put(format!("/accounting/accounts/{}", group_a.id))
        .acting_as(&user)
        .from(&format!("/accounting/accounts/{}/edit", group_a.id))
        .form([
            ("code", "9000"),
            ("name", "مجموعة تجريبية"),
            ("kind", "asset"),
            ("parent_id", group_b_id.as_str()),
            ("is_group", "on"),
        ])
        .await
        .assert_redirect_back_with_errors(&["parent_id"])
        .assert_invalid_messages(&[("parent_id", "الحساب الأب المختار ينشئ حلقة دائرية في الشجرة.")]);

    let unchanged = Account::find_or_fail(group_a.id).await?;
    assert_eq!(unchanged.parent_id, None);
    assert!(unchanged.is_group);

    Ok(())
}
