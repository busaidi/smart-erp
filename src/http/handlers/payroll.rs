use super::posting;
use crate::models::{AccessEvent, User};
use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use laravel::{db, lang};
use serde_json::{Value, json};

const URL: &str = "/employees/payroll";

async fn audit(actor: u64, action: &str, target: u64) -> laravel::Result<()> {
    AccessEvent::record(
        &format!("#{actor}"),
        "payroll.changed",
        &format!("{action}:{target}"),
        json!({}),
    )
    .await
}

async fn slips(owner: Option<u64>) -> laravel::Result<Value> {
    let text=db::query!("SELECT coalesce(json_agg(x),'[]')::text FROM (
        SELECT p.run_id,p.employee_id,p.employee_name,p.department,p.job_title,r.period,r.state,
        p.base::text,p.allowance::text,p.extra::text,p.benefit::text,p.deduction::text,p.advance::text,p.withholding::text,p.net::text
        FROM payslips p JOIN payroll_runs r ON r.id=p.run_id WHERE {owner}::bigint IS NULL OR
        (p.owner_id={owner} AND r.state IN ('approved','paid'))
        ORDER BY r.period DESC,p.employee_id) x").scalar::<String>().await?.unwrap_or_default();
    serde_json::from_str(&text).map_err(|_| laravel::abort(500))
}

pub mod personal {
    use super::*;
    pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
        laravel::abort_if(user.disabled, 403)?;
        let lines = slips(Some(user.id)).await?;
        Ok(inertia::render("Payroll", props! {lines}))
    }
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let members=db::query!("SELECT e.id,e.name,e.department,e.job_title,e.salary,coalesce(c.contract,''),coalesce(c.leave_days,0)-(SELECT count(*) FROM attendance a WHERE a.employee_id=e.id AND a.state='leave') FROM employees e LEFT JOIN employment c ON c.employee_id=e.id ORDER BY e.name").select_as::<(u64,String,String,String,Decimal,String,i64)>().await?;
    let contracts = db::query!("SELECT employee_id,user_id,starts,ends,leave_days FROM employment")
        .select_as::<(u64, Option<u64>, Date, Option<Date>, i32)>()
        .await?;
    let days=db::query!("SELECT employee_id,work_date,shift_name,state,minutes,extra_minutes FROM attendance ORDER BY work_date DESC,employee_id LIMIT 300").select_as::<(u64,Date,String,String,i32,i32)>().await?;
    let runs=db::query!("SELECT r.id,r.period,r.state,sum(p.net),r.voucher_id,j.journal_id FROM payroll_runs r JOIN payslips p ON p.run_id=r.id LEFT JOIN journal_sources j ON j.source_kind='payroll' AND j.source_id=r.id GROUP BY r.id,j.journal_id ORDER BY r.period DESC").select_as::<(u64,Date,String,Decimal,Option<u64>,Option<u64>)>().await?;
    let users = if user.is_admin() {
        db::query!("SELECT id,name FROM users WHERE NOT disabled ORDER BY name")
            .select_as::<(u64, String)>()
            .await?
    } else {
        vec![]
    };
    let today = posting::today().await?;
    let enabled = posting::enabled(today).await?;
    let funds = if enabled && user.permissions().await?.contains("accounting.approve") {
        db::query!("SELECT p.purpose,a.code||' '||a.name FROM posting_accounts p JOIN accounts a ON a.id=p.account_id WHERE split_part(p.purpose,':',1) IN ('cash','bank')").select_as::<(String,String)>().await?
    } else {
        vec![]
    };
    let grants = user.permissions().await?;
    let payroll = grants.contains("employees.payroll") || grants.contains("employees.approve");
    let lines = if payroll { slips(None).await? } else { json!([]) };
    let runs = if payroll { runs } else { vec![] };
    Ok(inertia::render(
        "Payroll",
        props! {members,contracts,days,runs,users,today,enabled,funds,lines,payroll},
    ))
}

pub mod contracts {
    use super::*;
    #[laravel::input]
    #[validate(authenticated)]
    pub struct Contract {
        #[validate(required)]
        employee_id: u64,
        user_id: Option<u64>,
        #[validate(required, max_length(90))]
        contract: String,
        #[validate(required)]
        starts: Date,
        ends: Option<Date>,
        #[validate(required, min_value(0))]
        leave_days: i32,
    }
    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        Valid(form): Valid<Contract>,
    ) -> laravel::Result<Redirect> {
        let Contract {
            employee_id: id,
            user_id,
            contract,
            starts,
            ends,
            leave_days,
        } = form;
        let admin = actor.is_admin();
        laravel::abort_if(!admin && user_id.is_some(), 403)?;
        db::transaction(async |_|{
            db::query!("LOCK TABLE employment IN SHARE ROW EXCLUSIVE MODE").statement().await?;
            if ends.is_some_and(|end|end<starts) || db::query!("SELECT EXISTS(SELECT 1 FROM employees WHERE id={id} AND hire_date<={starts})
                AND ({user_id}::bigint IS NULL OR EXISTS(SELECT 1 FROM users WHERE id={user_id} AND NOT disabled))
                AND NOT EXISTS(SELECT 1 FROM employment WHERE employee_id<>{id} AND (contract={contract} OR user_id={user_id}))
                AND NOT EXISTS(SELECT 1 FROM attendance WHERE employee_id={id} AND (work_date<{starts} OR work_date>{ends}))
                AND (SELECT count(*) FROM attendance WHERE employee_id={id} AND state='leave')<={leave_days}").scalar::<bool>().await?!=Some(true){
                invalid!(contract=>lang::get!("Check the contract, date and leave balance."));
            }
            db::query!("INSERT INTO employment VALUES({id},{user_id},{contract},{starts},{ends},{leave_days})
                ON CONFLICT(employee_id) DO UPDATE SET user_id=CASE WHEN {admin} THEN excluded.user_id ELSE employment.user_id END,
                contract=excluded.contract,starts=excluded.starts,ends=excluded.ends,leave_days=excluded.leave_days").insert().await?;
            audit(actor.id,"contract",id).await
        }).await?;
        Ok(Redirect::to(URL))
    }
}

pub mod attendance {
    use super::*;
    #[laravel::input]
    #[validate(authenticated)]
    pub struct Day {
        #[validate(required)]
        employee_id: u64,
        #[validate(required)]
        work_date: Date,
        #[validate(required, max_length(80))]
        shift_name: String,
        #[validate(required,one_of(["present","absent","leave"]))]
        state: String,
        #[validate(required, min_value(0), max_value(1440))]
        minutes: i32,
        #[validate(required, min_value(0), max_value(1440))]
        extra_minutes: i32,
    }
    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        Valid(form): Valid<Day>,
    ) -> laravel::Result<Redirect> {
        let Day {
            employee_id: id,
            work_date: date,
            shift_name,
            state,
            minutes,
            extra_minutes,
        } = form;
        db::transaction(async |_|{
            db::query!("SELECT id FROM payroll_runs WHERE period=date_trunc('month',{date}::date)::date FOR SHARE").scalar::<u64>().await?;
            db::query!("SELECT employee_id FROM employment WHERE employee_id={id} FOR UPDATE").scalar::<u64>().await?;
            if extra_minutes>minutes || (state!="present" && minutes!=0) || db::query!("SELECT employee_id FROM employment WHERE employee_id={id}
                AND {date} BETWEEN starts AND coalesce(ends,'infinity') AND ({state}<>'leave' OR leave_days>
                (SELECT count(*) FROM attendance WHERE employee_id={id} AND state='leave' AND work_date<>{date}))
                AND NOT EXISTS(SELECT 1 FROM payroll_runs WHERE period=date_trunc('month',{date}::date)::date AND state<>'draft')").scalar::<u64>().await?.is_none(){
                invalid!(work_date=>lang::get!("Check the contract, date and leave balance."));
            }
            db::query!("INSERT INTO attendance VALUES({id},{date},{shift_name},{state},{minutes},{extra_minutes})
                ON CONFLICT(employee_id,work_date) DO UPDATE SET shift_name=excluded.shift_name,state=excluded.state,minutes=excluded.minutes,extra_minutes=excluded.extra_minutes").insert().await?;
            audit(actor.id,"attendance",id).await
        }).await?;
        Ok(Redirect::to(URL))
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Pay {
    #[validate(required)]
    employee_id: u64,
    #[validate(required)]
    period: Date,
    #[validate(required, decimal(0, 3), min_value(0), max_value(9999999999.999))]
    base: Decimal,
    #[validate(required, decimal(0, 3), min_value(0), max_value(9999999999.999))]
    allowance: Decimal,
    #[validate(required, decimal(0, 3), min_value(0), max_value(9999999999.999))]
    extra: Decimal,
    #[validate(required, decimal(0, 3), min_value(0), max_value(9999999999.999))]
    benefit: Decimal,
    #[validate(required, decimal(0, 3), min_value(0), max_value(9999999999.999))]
    deduction: Decimal,
    #[validate(required, decimal(0, 3), min_value(0), max_value(9999999999.999))]
    advance: Decimal,
    #[validate(required, decimal(0, 3), min_value(0), max_value(9999999999.999))]
    withholding: Decimal,
}
pub async fn store(Authenticated(actor): Authenticated<User>, Valid(form): Valid<Pay>) -> laravel::Result<Redirect> {
    let Pay {
        employee_id: id,
        period,
        base,
        allowance,
        extra,
        benefit,
        deduction,
        advance,
        withholding,
    } = form;
    if period.day() != 1 || &base + &allowance + &extra + &benefit < &deduction + &advance + &withholding {
        invalid!(period=>lang::get!("Check payroll amounts, period and approval status."));
    }
    db::transaction(async |_|{
        db::query!("INSERT INTO payroll_runs(period) VALUES({period}) ON CONFLICT DO NOTHING").statement().await?;
        let Some(run)=db::query!("SELECT id FROM payroll_runs WHERE period={period} AND state='draft' FOR UPDATE").scalar::<u64>().await? else{
            invalid!(period=>lang::get!("Check payroll amounts, period and approval status."));
        };
        if db::query!("INSERT INTO payslips(run_id,employee_id,owner_id,employee_name,department,job_title,base,allowance,extra,benefit,deduction,advance,withholding)
            SELECT {run},e.id,c.user_id,e.name,e.department,e.job_title,{base},{allowance},{extra},{benefit},{deduction},{advance},{withholding}
            FROM employees e JOIN employment c ON c.employee_id=e.id WHERE e.id={id} AND c.starts<{period}::date+interval '1 month' AND coalesce(c.ends,'infinity')>={period}
            ON CONFLICT(run_id,employee_id) DO UPDATE SET base=excluded.base,allowance=excluded.allowance,extra=excluded.extra,benefit=excluded.benefit,
            deduction=excluded.deduction,advance=excluded.advance,withholding=excluded.withholding,owner_id=excluded.owner_id RETURNING employee_id").scalar::<u64>().await?.is_none(){
            invalid!(period=>lang::get!("Check the contract, date and leave balance."));
        }
        audit(actor.id,"draft",run).await
    }).await?;
    Ok(Redirect::to(URL))
}

pub mod review {
    use super::*;
    #[laravel::input]
    #[validate(authenticated)]
    pub struct Review {
        #[validate(required)]
        run_id: u64,
        #[validate(required,one_of(["review","draft","approve","pay"]))]
        action: String,
        fund: Option<String>,
    }
    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        Valid(form): Valid<Review>,
    ) -> laravel::Result<Redirect> {
        let Review {
            run_id: id,
            action,
            fund,
        } = form;
        let who = actor.id;
        db::transaction(async |_|{
            let (state,period)=db::query!("SELECT state,period FROM payroll_runs WHERE id={id} FOR UPDATE").select_as::<(String,Date)>().await?.pop().ok_or_else(||laravel::abort(404))?;
            let (net,advance,withholding)=db::query!("SELECT sum(net),sum(advance),sum(withholding) FROM payslips WHERE run_id={id} HAVING count(*)>0").select_as::<(Decimal,Decimal,Decimal)>().await?.pop().ok_or_else(||laravel::abort(422))?;
            match (state.as_str(),action.as_str()){
                ("draft","review")=>{
                    db::query!("UPDATE payroll_runs SET state='review',reviewer={who} WHERE id={id}").update().await?;
                }
                ("review","draft")=>{
                    db::query!("UPDATE payroll_runs SET state='draft',reviewer=NULL WHERE id={id}").update().await?;
                }
                ("review","approve")=>{
                    db::query!("SELECT c.employee_id FROM employment c JOIN payslips s ON s.employee_id=c.employee_id WHERE s.run_id={id} ORDER BY c.employee_id FOR SHARE OF c").select_as::<u64>().await?;
                    if db::query!("SELECT EXISTS(SELECT 1 FROM payslips s JOIN employment c ON c.employee_id=s.employee_id WHERE s.run_id={id}
                        AND (s.owner_id IS DISTINCT FROM c.user_id OR c.ends<{period} OR c.starts>={period}::date+interval '1 month'))").scalar::<bool>().await?==Some(true){
                        invalid!(status=>lang::get!("Contract changed. Return to draft and save the affected line again."));
                    }
                    if posting::enabled(period).await?{
                        let mut entry=posting::Entry::default();
                        entry.pair("wages","wages_due",net);
                        entry.pair("wages","staff_advances",advance);
                        entry.pair("wages","withholding",withholding);
                        entry.post("payroll",id,who,period).await?;
                    }
                    db::query!("UPDATE payroll_runs SET state='approved',approver={who} WHERE id={id}").update().await?;
                }
                ("approved","pay")=>{
                    laravel::abort_if(!actor.permissions().await?.contains("accounting.approve"),403)?;
                    let date=posting::today().await?;
                    let fund=fund.unwrap_or_default();
                    if !posting::enabled(date).await? || period>date || net<=Decimal::default() ||
                        db::query!("SELECT journal_id FROM journal_sources WHERE source_kind='payroll' AND source_id={id}").scalar::<u64>().await?.is_none() ||
                        db::query!("SELECT account_id FROM posting_accounts WHERE purpose={fund} AND split_part(purpose,':',1) IN ('bank','cash') FOR SHARE").scalar::<u64>().await?.is_none(){
                        invalid!(status=>lang::get!("Check payroll amounts, period and approval status."));
                    }
                    let reference=format!("PAY-{period}");
                    let Some(voucher)=db::query!("INSERT INTO treasury_vouchers(reference,kind,fund,amount,entry_date,description,actor_id)
                        VALUES({reference},'expense',{fund},{net},{date},{reference},{who}) ON CONFLICT DO NOTHING RETURNING id").scalar::<u64>().await? else{
                        invalid!(status=>lang::get!("Check payroll amounts, period and approval status."));
                    };
                    let mut entry=posting::Entry::default();
                    entry.pair("wages_due",&fund,net);
                    entry.post("voucher",voucher,who,date).await?;
                    db::query!("UPDATE payroll_runs SET state='paid',voucher_id={voucher} WHERE id={id}").update().await?;
                }
                _=>invalid!(status=>lang::get!("Check payroll amounts, period and approval status.")),
            }
            audit(who,&action,id).await
        }).await?;
        Ok(Redirect::to(URL))
    }
}
