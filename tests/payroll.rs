use app::models::{Account, Employee, User};
use laravel::time::civil::Date;
use laravel::{db, model::create, numeric::Decimal, testing::prelude::*};

const URL: &str = "/employees/payroll";
const REVIEW: &str = "/employees/payroll/review";

#[laravel::test]
async fn private_slips_match_the_journal_and_payment_cannot_repeat(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let first = User::factory().with_role("sales").create().await?;
    let second = User::factory().with_role("hr").create().await?;
    let month = "2026-01-01";
    for user in [&first, &second] {
        let employee = create!(Employee {
            name: &user.name,
            job_title: "Clerk",
            department: "Sales",
            salary: Decimal::from(500),
            hire_date: month.parse::<Date>().unwrap()
        })
        .await?;
        let id = employee.id;
        app.post("/employees/contracts")
            .acting_as(&admin)
            .json(json!({"employee_id":id,"user_id":user.id,"contract":format!("C{id}"),"starts":month,"leave_days":1}))
            .await
            .assert_redirect_to(URL);
        let day =
            json!({"employee_id":id,"work_date":month,"state":"leave","shift_name":"AM","minutes":0,"extra_minutes":0});
        let mut other = day.clone();
        other["work_date"] = json!("2026-01-02");
        app.post("/employees/attendance")
            .acting_as(&admin)
            .json(day)
            .await
            .assert_redirect_to(URL);
        app.post("/employees/attendance")
            .acting_as(&admin)
            .json(other)
            .await
            .assert_status(422);
        let line = json!({"employee_id":id,"period":month,"base":"500.000","extra":"10.125","benefit":"100","allowance":"25","deduction":"5","advance":"50","withholding":"20"});
        for _ in 0..2 {
            app.post(URL)
                .acting_as(&admin)
                .json(line.clone())
                .await
                .assert_redirect_to(URL);
        }
    }
    app.get(URL).acting_as(&first).await.assert_status(403);
    app.get(URL)
        .acting_as(&second)
        .await
        .assert_inertia()
        .has_count("lines", 0)
        .has_count("runs", 0);
    app.get(URL)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("lines", 2)
        .equals("runs.0.3", "1120.250");
    let run = db::query!("SELECT id FROM payroll_runs")
        .scalar::<u64>()
        .await?
        .unwrap();
    let review = json!({"action":"review","run_id":run});
    app.post(REVIEW)
        .acting_as(&second)
        .json(review.clone())
        .await
        .assert_status(403);
    app.post(REVIEW)
        .acting_as(&admin)
        .json(review)
        .await
        .assert_redirect_to(URL);
    app.get("/payslips")
        .acting_as(&first)
        .await
        .assert_inertia()
        .has_count("lines", 0);
    db::query!("UPDATE company_settings SET posting_from='2026-01-01'")
        .update()
        .await?;
    let approve = json!({"action":"approve","run_id":run});
    app.post(REVIEW)
        .acting_as(&admin)
        .json(approve.clone())
        .await
        .assert_status(422);
    for (purpose, kind) in [
        ("wages", "expense"),
        ("wages_due", "liability"),
        ("staff_advances", "asset"),
        ("withholding", "liability"),
        ("bank", "asset"),
    ] {
        let id = create!(Account {
            code: purpose,
            name: purpose,
            kind
        })
        .await?
        .id;
        db::query!("INSERT INTO posting_accounts VALUES({purpose},{id})")
            .insert()
            .await?;
    }
    app.post(REVIEW)
        .acting_as(&admin)
        .json(approve)
        .await
        .assert_redirect_to(URL);
    for user in [&first, &second] {
        app.get("/payslips?employee_id=1")
            .acting_as(user)
            .await
            .assert_inertia()
            .has_count("lines", 1)
            .equals("lines.0.employee_name", &user.name)
            .equals("lines.0.net", "560.125");
    }
    let pay = json!({"action":"pay","run_id":run,"fund":"bank"});
    app.post(REVIEW)
        .acting_as(&admin)
        .json(pay.clone())
        .await
        .assert_redirect_to(URL);
    app.post(REVIEW).acting_as(&admin).json(pay).await.assert_status(422);
    app.assert_database_count("treasury_vouchers", 1).await;
    let voucher = db::query!("SELECT id FROM treasury_vouchers")
        .scalar::<u64>()
        .await?
        .unwrap();
    app.post("/accounting/treasury/corrections")
        .acting_as(&admin)
        .json(json!({"id":voucher,"action":"reverse","reason":"Test"}))
        .await
        .assert_status(422);
    app.get("/accounting/treasury")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("vouchers.0.payroll", true);
    assert_eq!(db::query!("SELECT sum(l.credit)::text FROM journal_entry_lines l JOIN posting_accounts a ON a.account_id=l.account_id WHERE a.purpose='bank'").scalar::<String>().await?.as_deref(),Some("1120.250"));
    assert_eq!(db::query!("SELECT count(*) FROM (SELECT journal_entry_id FROM journal_entry_lines GROUP BY journal_entry_id HAVING sum(debit)=sum(credit)) t").scalar::<i64>().await?,Some(2));
    Ok(())
}

async fn policy(app: &Application, actor: &User, key: &str, value: &str) {
    let url = "/admin/settings/policies";
    app.post(url)
        .acting_as(actor)
        .json(json!({"key":key,"value":value,"reason":"Approved test policy"}))
        .await
        .assert_redirect_to(url);
}

#[laravel::test]
async fn contract_renewal_preserves_leave_and_prevents_overlapping_overnight_shifts(
    app: Application,
) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    let worker = create!(Employee {
        name: "Operator",
        job_title: "Operator",
        department: "Factory",
        salary: Decimal::from(500),
        hire_date: "2026-01-01".parse::<Date>().unwrap()
    })
    .await?;
    let id = worker.id;
    for (key, val) in [
        ("work_schedule", "shifts"),
        ("workday_minutes", "480"),
        ("leave_unit", "half_day"),
    ] {
        policy(&app, &admin, key, val).await;
    }
    let contract = |number: &str, starts: &str, ends: &str| json!({"employee_id":id,"contract":number,"starts":starts,"ends":ends,"leave_days":1});
    app.post("/employees/contracts")
        .acting_as(&admin)
        .json(contract("OLD", "2026-01-01", "2026-01-15"))
        .await
        .assert_redirect_to(URL);
    app.post("/employees/contracts")
        .acting_as(&admin)
        .json(contract("OVERLAP", "2026-01-15", "2026-01-31"))
        .await
        .assert_status(422);
    let record = |date: &str, start: &str, minutes| json!({"employee_id":id,"shift_name":"Shift","state":"present","work_date":date,"start_time":start,"minutes":minutes,"extra_minutes":0});
    let d = "/employees/attendance";
    app.post(d)
        .acting_as(&admin)
        .json(record("2026-01-01", "23:00", 180))
        .await
        .assert_redirect_to(URL);
    app.post(d)
        .acting_as(&admin)
        .json(record("2026-01-02", "01:59", 60))
        .await
        .assert_status(422);
    app.post(d)
        .acting_as(&admin)
        .json(record("2026-01-02", "02:00", 60))
        .await
        .assert_redirect_to(URL);
    app.post(d)
        .acting_as(&admin)
        .json(record("2026-01-15", "23:00", 120))
        .await
        .assert_status(422);
    for (day, expected) in [("2026-01-05", 302), ("2026-01-06", 302), ("2026-01-07", 422)] {
        app.post(d).acting_as(&admin).json(json!({"employee_id":id,"shift_name":"Leave","state":"leave","work_date":day,"start_time":"08:00","minutes":0,"extra_minutes":0,"leave_minutes":240})).await.assert_status(expected);
    }
    app.post("/employees/contracts")
        .acting_as(&admin)
        .json(contract("NEW", "2026-01-16", "2026-12-31"))
        .await
        .assert_redirect_to(URL);
    app.get(URL)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("history", 1)
        .equals("members.0.6", "1.000");
    app.post(URL).acting_as(&admin).json(json!({"employee_id":id,"period":"2026-01-01","base":"500","extra":"0","allowance":"0","advance":"0","deduction":"0","benefit":"0","withholding":"0"})).await.assert_redirect_to(URL);
    assert_eq!(
        db::query!("SELECT jsonb_array_length(contracts_snapshot) FROM payslips")
            .scalar::<i32>()
            .await?,
        Some(2)
    );
    Ok(())
}

#[laravel::test]
async fn attendance_rates_are_frozen_and_installments_match_the_net(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    for (key, val) in [
        ("payroll_mode", "attendance"),
        ("payroll_hour_rate", "10"),
        ("payroll_extra_rate", "15"),
        ("payroll_pay", "parts"),
    ] {
        policy(&app, &admin, key, val).await;
    }
    let month = db::query!("SELECT date_trunc('month',now() AT TIME ZONE 'Asia/Muscat')::date")
        .scalar::<Date>()
        .await?
        .unwrap();
    let id = create!(Employee {
        name: "Operator",
        job_title: "Operator",
        department: "Factory",
        salary: Decimal::from(500),
        hire_date: month
    })
    .await?
    .id;
    app.post("/employees/contracts")
        .acting_as(&admin)
        .json(json!({"employee_id":id,"contract":"NEW","starts":month,"leave_days":0}))
        .await
        .assert_redirect_to(URL);
    let work = |minutes| json!({"employee_id":id,"work_date":month,"shift_name":"Day","state":"present","minutes":minutes,"extra_minutes":30});
    let draft = json!({"employee_id":id,"period":month,"base":"900","extra":"900","allowance":"0","advance":"0","deduction":"0","benefit":"0","withholding":"0"});
    app.post(URL)
        .acting_as(&admin)
        .json(draft.clone())
        .await
        .assert_status(422);
    app.post("/employees/attendance")
        .acting_as(&admin)
        .json(work(60))
        .await
        .assert_redirect_to(URL);
    app.post(URL)
        .acting_as(&admin)
        .json(draft.clone())
        .await
        .assert_redirect_to(URL);
    let run = db::query!("SELECT id FROM payroll_runs")
        .scalar::<u64>()
        .await?
        .unwrap();
    let review = json!({"run_id":run,"action":"review"});
    app.post("/employees/attendance")
        .acting_as(&admin)
        .json(work(90))
        .await
        .assert_redirect_to(URL);
    app.post(REVIEW)
        .acting_as(&admin)
        .json(review.clone())
        .await
        .assert_status(422);
    policy(&app, &admin, "payroll_hour_rate", "99").await;
    app.post(URL)
        .acting_as(&admin)
        .json(draft)
        .await
        .assert_redirect_to(URL);
    app.get(URL)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("lines.0.net", "17.500");
    app.post(REVIEW)
        .acting_as(&admin)
        .json(review)
        .await
        .assert_redirect_to(URL);
    for (purpose, kind) in [
        ("wages", "expense"),
        ("wages_due", "liability"),
        ("staff_advances", "asset"),
        ("withholding", "liability"),
        ("bank", "asset"),
    ] {
        let account = create!(Account {
            code: purpose,
            name: purpose,
            kind
        })
        .await?
        .id;
        db::query!("INSERT INTO posting_accounts VALUES({purpose},{account})")
            .insert()
            .await?;
    }
    db::query!("UPDATE company_settings SET posting_from={month}")
        .update()
        .await?;
    app.post(REVIEW)
        .acting_as(&admin)
        .json(json!({"run_id":run,"action":"approve","accrued_on":month}))
        .await
        .assert_redirect_to(URL);
    for (payment, paid, code) in [
        ("10", "0", 302),
        ("10", "0", 422),
        ("8", "10", 422),
        ("7.5", "10", 302),
        ("7.5", "10", 422),
    ] {
        app.post(REVIEW)
            .acting_as(&admin)
            .json(json!({"run_id":run,"action":"pay","fund":"bank","payment":payment,"expected_paid":paid}))
            .await
            .assert_status(code);
    }
    app.assert_database_count("payroll_payments", 2).await;
    app.assert_database_has("payroll_runs", json!({"id":run,"state":"paid"}))
        .await;
    assert_eq!(
        db::query!("SELECT sum(amount)::text FROM treasury_vouchers")
            .scalar::<String>()
            .await?
            .as_deref(),
        Some("17.500")
    );
    Ok(())
}

#[laravel::test]
async fn mixed_pay_keeps_base_and_requires_review_after_contract_edits(app: Application) -> laravel::Result<()> {
    let admin = User::factory().with_role("admin").create().await?;
    for (key, val) in [
        ("payroll_mode", "mixed"),
        ("payroll_extra_rate", "6"),
        ("workday_minutes", "480"),
        ("leave_unit", "hour"),
        ("work_schedule", "shifts"),
    ] {
        policy(&app, &admin, key, val).await;
    }
    let period = db::query!("SELECT date_trunc('month',now() AT TIME ZONE 'Asia/Muscat')::date")
        .scalar::<Date>()
        .await?
        .unwrap();
    let id = create!(Employee {
        name: "QA",
        job_title: "QA",
        department: "Factory",
        salary: Decimal::from(500),
        hire_date: period
    })
    .await?
    .id;
    let contract =
        |days| json!({"employee_id":id,"user_id":admin.id,"contract":"QA","starts":period,"leave_days":days});
    app.post("/employees/contracts")
        .acting_as(&admin)
        .json(contract(1))
        .await
        .assert_redirect_to(URL);
    app.post("/employees/attendance").acting_as(&admin).json(json!({"employee_id":id,"shift_name":"Work","work_date":period,"state":"present","start_time":"08:00","minutes":360,"extra_minutes":30})).await.assert_redirect_to(URL);
    app.post("/employees/attendance").acting_as(&admin).json(json!({"employee_id":id,"shift_name":"Leave","work_date":period,"state":"leave","start_time":"14:00","minutes":0,"extra_minutes":0,"leave_minutes":120})).await.assert_redirect_to(URL);
    app.get(URL)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("members.0.6", "0.750");
    let line = json!({"employee_id":id,"period":period,"base":"500","extra":"0","allowance":"0","advance":"0","deduction":"0","benefit":"0","withholding":"0"});
    app.post(URL)
        .acting_as(&admin)
        .json(line.clone())
        .await
        .assert_redirect_to(URL);
    let run = db::query!("SELECT id FROM payroll_runs")
        .scalar::<u64>()
        .await?
        .unwrap();
    let review = |action: &str| json!({"run_id":run,"action":action});
    app.post(REVIEW)
        .acting_as(&admin)
        .json(review("review"))
        .await
        .assert_redirect_to(URL);
    app.post("/employees/contracts")
        .acting_as(&admin)
        .json(contract(2))
        .await
        .assert_redirect_to(URL);
    app.post(REVIEW)
        .acting_as(&admin)
        .json(review("approve"))
        .await
        .assert_status(422);
    app.post(REVIEW)
        .acting_as(&admin)
        .json(review("draft"))
        .await
        .assert_redirect_to(URL);
    app.post(URL).acting_as(&admin).json(line).await.assert_redirect_to(URL);
    for action in ["review", "approve"] {
        app.post(REVIEW)
            .acting_as(&admin)
            .json(review(action))
            .await
            .assert_redirect_to(URL);
    }
    app.post("/employees/contracts")
        .acting_as(&admin)
        .json(contract(3))
        .await
        .assert_redirect_to(URL);
    app.get("/payslips")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("lines.0.net", "503.000");
    Ok(())
}
