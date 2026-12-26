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
