use super::{policies, posting};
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
        SELECT p.run_id,p.employee_id,p.employee_name,p.department,p.job_title,r.period,r.state,r.pay_mode,p.regular_minutes,p.overtime_minutes,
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
    let members=db::query!("SELECT e.id,e.name,e.department,e.job_title,e.salary,coalesce(c.contract,''),round(coalesce(c.leave_days,0)-coalesce((SELECT sum(leave_units) FROM attendance a WHERE a.employee_id=e.id AND a.work_date>=c.starts),0),3) FROM employees e LEFT JOIN employment c ON c.employee_id=e.id ORDER BY e.name").select_as::<(u64,String,String,String,Decimal,String,Decimal)>().await?;
    let contracts = db::query!("SELECT employee_id,user_id,starts,ends,leave_days FROM employment")
        .select_as::<(u64, Option<u64>, Date, Option<Date>, i32)>()
        .await?;
    let history =
        db::query!("SELECT employee_id,contract,starts,ends,leave_days FROM contract_history ORDER BY ends DESC")
            .select_as::<(u64, String, Date, Date, i32)>()
            .await?;
    let days = db::query!(
        "SELECT employee_id,work_date,shift_name,state,minutes,extra_minutes,
        to_char(work_date+shift_start*interval '1 minute','HH24:MI'),duration FROM attendance
        ORDER BY work_date DESC,employee_id,shift_start LIMIT 300"
    )
    .select_as::<(u64, Date, String, String, i32, i32, String, i32)>()
    .await?;
    let schedule = policies::value("work_schedule", None).await?;
    let leave_unit = policies::value("leave_unit", None).await?;
    let workday = policies::value("workday_minutes", None).await?;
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
    let details = if payroll {
        let raw=db::query!("SELECT coalesce(jsonb_agg(jsonb_build_object('id',r.id,'mode',r.pay_mode,'hourly',r.hourly::text,
            'overtime',r.overtime::text,'installments',r.installments,'accrued',r.accrued_on,'paid',coalesce(paid,0)::text,
            'payments',payments)), '[]'::jsonb)::text FROM payroll_runs r LEFT JOIN LATERAL
            (SELECT sum(v.amount) paid,jsonb_agg(jsonb_build_array(v.id,v.entry_date,v.amount::text) ORDER BY v.id) payments
            FROM payroll_payments p JOIN treasury_vouchers v ON v.id=p.voucher_id WHERE p.run_id=r.id) v ON true").scalar::<String>().await?.unwrap_or_default();
        serde_json::from_str::<Value>(&raw)?
    } else {
        json!([])
    };
    let rules = if payroll {
        let raw=db::query!("SELECT coalesce(jsonb_agg(jsonb_build_array(key,value,effective_on) ORDER BY effective_on DESC,id DESC),'[]'::jsonb)::text
            FROM operating_policies WHERE key IN ('payroll_mode','payroll_hour_rate','payroll_extra_rate') AND party IS NULL AND effective_on<={today}").scalar::<String>().await?.unwrap_or_default();
        serde_json::from_str::<Value>(&raw)?
    } else {
        json!([])
    };
    Ok(inertia::render(
        "Payroll",
        props! {members,contracts,history,days,schedule,leave_unit,workday,runs,details,rules,users,today,enabled,funds,lines,payroll},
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
            // Renew only after a closed contract. Preserve its owner and leave entitlement.
            if db::query!("SELECT employee_id FROM employment WHERE employee_id={id} AND contract<>{contract} AND ends<{starts}")
                .scalar::<u64>().await?.is_some(){
                db::query!("INSERT INTO contract_history(employee_id,user_id,contract,starts,ends,leave_days)
                    SELECT employee_id,user_id,contract,starts,ends,leave_days FROM employment WHERE employee_id={id}").insert().await?;
            }
            if ends.is_some_and(|end|end<starts) || db::query!("SELECT EXISTS(SELECT 1 FROM employees WHERE id={id} AND hire_date<={starts})
                AND ({user_id}::bigint IS NULL OR EXISTS(SELECT 1 FROM users WHERE id={user_id} AND NOT disabled))
                AND NOT EXISTS(SELECT 1 FROM employment WHERE employee_id={id} AND contract<>{contract} AND (ends IS NULL OR ends>={starts}))
                AND NOT EXISTS(SELECT 1 FROM employment WHERE employee_id<>{id} AND (contract={contract} OR user_id={user_id}))
                AND NOT EXISTS(SELECT 1 FROM contract_history WHERE contract={contract} OR (employee_id={id} AND ends>={starts}))
                AND NOT EXISTS(SELECT 1 FROM attendance a WHERE employee_id={id}
                    AND NOT EXISTS(SELECT 1 FROM contract_history h WHERE h.employee_id={id} AND a.work_date BETWEEN h.starts AND h.ends)
                    AND (work_date<{starts} OR work_date+(shift_start+duration-1)/1440>{ends}))
                AND coalesce((SELECT round(sum(leave_units),6) FROM attendance WHERE employee_id={id} AND work_date>={starts}),0)<={leave_days}").scalar::<bool>().await?!=Some(true){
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
        start_time: Option<String>,
        #[validate(min_value(1), max_value(1440))]
        leave_minutes: Option<i32>,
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
            start_time,
            leave_minutes,
            state,
            minutes,
            extra_minutes,
        } = form;
        let shifts = policies::value("work_schedule", None).await? == "shifts";
        let start = if shifts {
            let Some((h, m)) = start_time
                .as_deref()
                .and_then(|t| t.split_once(':'))
                .and_then(|(h, m)| Some((h.parse::<i32>().ok()?, m.parse::<i32>().ok()?)))
                .filter(|(h, m)| (0..24).contains(h) && (0..60).contains(m))
            else {
                invalid!(work_date=>lang::get!("Check the shift start, duration and overlapping hours."));
            };
            h * 60 + m
        } else {
            0
        };
        let mut duration = if shifts && state == "present" { minutes } else { 1440 };
        let mut units = Decimal::default();
        if state == "leave" {
            units = Decimal::from(1);
            let unit = policies::value("leave_unit", None).await?;
            if unit != "day" {
                let full = policies::value("workday_minutes", None)
                    .await?
                    .parse::<i32>()
                    .unwrap_or_default();
                if full == 0 || unit == "half_day" && full % 2 != 0 {
                    invalid!(work_date=>lang::get!("Configure the working day before recording partial leave."));
                }
                let q = leave_minutes.unwrap_or(full);
                if q > full
                    || unit == "half_day" && q != full && q != full / 2
                    || unit == "hour" && q != full && q % 60 != 0
                {
                    invalid!(work_date=>lang::get!("Check the contract, date and leave balance."));
                }
                duration = q;
                units = (Decimal::from(q) / Decimal::from(full)).round(9);
            }
        }
        if extra_minutes > minutes || (state != "present" && minutes != 0) || duration == 0 {
            invalid!(work_date=>lang::get!("Check the shift start, duration and overlapping hours."));
        }
        let last = (start + duration - 1) / 1440;
        db::transaction(async |_|{
            db::query!("SELECT id FROM payroll_runs WHERE period BETWEEN date_trunc('month',{date}::date)::date
                AND date_trunc('month',{date}::date+{last}::int)::date ORDER BY id FOR SHARE").select_as::<u64>().await?;
            db::query!("SELECT employee_id FROM employment WHERE employee_id={id} FOR UPDATE").scalar::<u64>().await?;
            if db::query!("SELECT employee_id FROM contract_periods c WHERE employee_id={id}
                AND {date}>=starts AND {date}::date+{last}::int<=coalesce(ends,'infinity')
                AND round({units}::numeric + coalesce((SELECT sum(leave_units) FROM attendance WHERE employee_id={id}
                    AND work_date BETWEEN c.starts AND coalesce(c.ends,'infinity') AND (work_date,shift_start)<>({date},{start})),0),6)<=leave_days
                AND NOT EXISTS(SELECT 1 FROM payroll_runs WHERE period BETWEEN date_trunc('month',{date}::date)::date
                    AND date_trunc('month',{date}::date+{last}::int)::date AND state<>'draft')").scalar::<u64>().await?.is_none(){
                invalid!(work_date=>lang::get!("Check the contract, date and leave balance."));
            }
            if db::query!("SELECT EXISTS(SELECT 1 FROM attendance WHERE employee_id={id} AND (work_date,shift_start)<>({date},{start})
                AND work_date BETWEEN {date}::date-1 AND {date}::date+1
                AND ((NOT {shifts} AND work_date={date}) OR ((work_date-{date}::date)*1440+shift_start<{start}+{duration}
                    AND (work_date-{date}::date)*1440+shift_start+duration>{start})))").scalar::<bool>().await?==Some(true) {
                invalid!(work_date=>lang::get!("Check the shift start, duration and overlapping hours."));
            }
            db::query!("INSERT INTO attendance(employee_id,work_date,shift_name,state,minutes,extra_minutes,shift_start,duration,leave_units)
                VALUES({id},{date},{shift_name},{state},{minutes},{extra_minutes},{start},{duration},{units})
                ON CONFLICT(employee_id,work_date,shift_start) DO UPDATE SET shift_name=excluded.shift_name,state=excluded.state,
                minutes=excluded.minutes,extra_minutes=excluded.extra_minutes,duration=excluded.duration,leave_units=excluded.leave_units").insert().await?;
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
    if period.day() != 1 {
        invalid!(period=>lang::get!("Check payroll amounts, period and approval status."));
    }
    db::transaction(async |_|{
        // The first draft fixes the rates and payment mode for every line in this run.
        db::query!("LOCK TABLE operating_policies IN SHARE MODE").statement().await?;
        let day=db::query!("SELECT least((now() AT TIME ZONE 'Asia/Muscat')::date,({period}::date+interval '1 month - 1 day')::date)")
            .scalar::<Date>().await?.ok_or_else(||laravel::abort(500))?;
        let mode=policies::value_on("payroll_mode",None,day).await?;
        let hourly=policies::value_on("payroll_hour_rate",None,day).await?.parse::<Decimal>().map_err(|_|laravel::abort(500))?;
        let overtime=policies::value_on("payroll_extra_rate",None,day).await?.parse::<Decimal>().map_err(|_|laravel::abort(500))?;
        let parts=policies::value_on("payroll_pay",None,day).await?=="parts";
        db::query!("INSERT INTO payroll_runs(period,pay_mode,hourly,overtime,installments) VALUES({period},{mode},{hourly},{overtime},{parts}) ON CONFLICT DO NOTHING").statement().await?;
        let Some((run,mode,hourly,overtime))=db::query!("SELECT id,pay_mode,hourly,overtime FROM payroll_runs WHERE period={period} AND state='draft' FOR UPDATE")
            .select_as::<(u64,String,Decimal,Decimal)>().await?.pop() else{
            invalid!(period=>lang::get!("Check payroll amounts, period and approval status."));
        };
        db::query!("SELECT employee_id FROM employment WHERE employee_id={id} FOR SHARE").scalar::<u64>().await?;
        let (regular,additional)=db::query!("SELECT coalesce(sum(minutes-extra_minutes),0)::int,coalesce(sum(extra_minutes),0)::int
            FROM attendance WHERE employee_id={id} AND state='present' AND work_date>={period} AND work_date<{period}::date+interval '1 month'")
            .select_as::<(i32,i32)>().await?.pop().ok_or_else(||laravel::abort(500))?;
        if mode!="manual" && ((mode=="attendance" && (hourly<=Decimal::default() || regular+additional==0))
            || additional>0 && overtime<=Decimal::default()){
            invalid!(period=>lang::get!("Check attendance and configure hourly rates for this payroll period."));
        }
        let calculated=|time:i32,rate:Decimal|(Decimal::from(time)*rate/Decimal::from(60)).round(3);
        let base=if mode=="attendance"{calculated(regular,hourly)}else{base};
        let extra=if mode!="manual"{calculated(additional,overtime)}else{extra};
        if &base+&allowance+&extra+&benefit < &deduction+&advance+&withholding ||
            base>=Decimal::from(10000000000i64) || extra>=Decimal::from(10000000000i64) {
            invalid!(period=>lang::get!("Check payroll amounts, period and approval status."));
        }
        if db::query!("INSERT INTO payslips(run_id,employee_id,owner_id,employee_name,department,job_title,base,allowance,extra,benefit,deduction,advance,withholding,regular_minutes,overtime_minutes,contracts_snapshot)
            SELECT {run},e.id,min(c.user_id),e.name,e.department,e.job_title,{base},{allowance},{extra},{benefit},{deduction},{advance},{withholding},{regular},{additional},
                jsonb_agg(to_jsonb(c) ORDER BY c.starts)
            FROM employees e JOIN contract_periods c ON c.employee_id=e.id WHERE e.id={id} AND c.starts<{period}::date+interval '1 month' AND coalesce(c.ends,'infinity')>={period}
            GROUP BY e.id HAVING count(DISTINCT coalesce(c.user_id,0))=1
            ON CONFLICT(run_id,employee_id) DO UPDATE SET base=excluded.base,allowance=excluded.allowance,extra=excluded.extra,benefit=excluded.benefit,
            deduction=excluded.deduction,advance=excluded.advance,withholding=excluded.withholding,owner_id=excluded.owner_id,
            regular_minutes=excluded.regular_minutes,overtime_minutes=excluded.overtime_minutes,contracts_snapshot=excluded.contracts_snapshot
            RETURNING employee_id").scalar::<u64>().await?.is_none(){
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
        accrued_on: Option<Date>,
        #[validate(decimal(0, 3), min_value(0.001), max_value(999999999999.999))]
        payment: Option<Decimal>,
        #[validate(decimal(0, 3), min_value(0))]
        expected_paid: Option<Decimal>,
    }
    pub async fn store(
        Authenticated(actor): Authenticated<User>,
        Valid(form): Valid<Review>,
    ) -> laravel::Result<Redirect> {
        let Review {
            run_id: id,
            action,
            fund,
            accrued_on,
            payment,
            expected_paid,
        } = form;
        let who = actor.id;
        db::transaction(async |_|{
            let (state,period,parts,mode,accrual)=db::query!("SELECT state,period,installments,pay_mode,accrued_on FROM payroll_runs WHERE id={id} FOR UPDATE").select_as::<(String,Date,bool,String,Option<Date>)>().await?.pop().ok_or_else(||laravel::abort(404))?;
            let (net,advance,withholding)=db::query!("SELECT sum(net),sum(advance),sum(withholding) FROM payslips WHERE run_id={id} HAVING count(*)>0").select_as::<(Decimal,Decimal,Decimal)>().await?.pop().ok_or_else(||laravel::abort(422))?;
            if action=="review" || action=="approve" {
                db::query!("SELECT c.employee_id FROM employment c JOIN payslips s ON s.employee_id=c.employee_id WHERE s.run_id={id} ORDER BY c.employee_id FOR SHARE OF c").select_as::<u64>().await?;
                if db::query!("SELECT EXISTS(SELECT 1 FROM payslips s LEFT JOIN LATERAL
                    (SELECT jsonb_agg(to_jsonb(c) ORDER BY c.starts) snapshot,min(c.user_id) owner_id
                    FROM contract_periods c WHERE c.employee_id=s.employee_id AND c.starts<{period}::date+interval '1 month' AND coalesce(c.ends,'infinity')>={period}) c ON true
                    WHERE s.run_id={id} AND (c.snapshot IS NULL OR s.owner_id IS DISTINCT FROM c.owner_id OR
                    (s.contracts_snapshot IS NOT NULL AND s.contracts_snapshot<>c.snapshot)))").scalar::<bool>().await?==Some(true){
                    invalid!(status=>lang::get!("Contract changed. Return to draft and save the affected line again."));
                }
                if mode!="manual" && db::query!("SELECT EXISTS(SELECT 1 FROM payslips s
                    LEFT JOIN LATERAL (SELECT coalesce(sum(minutes-extra_minutes),0) regular,coalesce(sum(extra_minutes),0) overtime
                        FROM attendance WHERE employee_id=s.employee_id AND work_date>={period} AND work_date<{period}::date+interval '1 month' AND state='present') a ON true
                    WHERE s.run_id={id} AND (s.overtime_minutes IS DISTINCT FROM a.overtime OR s.regular_minutes IS DISTINCT FROM a.regular))").scalar::<bool>().await?==Some(true) {
                    invalid!(status=>lang::get!("Attendance has changed. Save the payroll line again."));
                }
            }
            match (state.as_str(),action.as_str()){
                ("draft","review")=>{
                    db::query!("UPDATE payroll_runs SET state='review',reviewer={who} WHERE id={id}").update().await?;
                }
                ("review","draft")=>{
                    db::query!("UPDATE payroll_runs SET state='draft',reviewer=NULL WHERE id={id}").update().await?;
                }
                ("review","approve")=>{
                    let date=accrued_on.unwrap_or(period);
                    if date.month()!=period.month() || date.year()!=period.year() {
                        invalid!(status=>lang::get!("Check the payroll accrual date."));
                    }
                    if posting::enabled(date).await?{
                        let mut entry=posting::Entry::default();
                        entry.pair("wages","wages_due",net);
                        entry.pair("wages","staff_advances",advance);
                        entry.pair("wages","withholding",withholding);
                        entry.post("payroll",id,who,date).await?;
                    }
                    db::query!("UPDATE payroll_runs SET state='approved',approver={who},accrued_on={date} WHERE id={id}").update().await?;
                }
                ("approved","pay")=>{
                    laravel::abort_if(!actor.permissions().await?.contains("accounting.approve"),403)?;
                    let date=posting::today().await?;
                    let fund=fund.unwrap_or_default();
                    if !posting::enabled(date).await? || accrual.unwrap_or(period)>date || net<=Decimal::default() ||
                        db::query!("SELECT journal_id FROM journal_sources s JOIN journal_entries j ON j.id=s.journal_id WHERE j.status='posted' AND s.source_kind='payroll' AND s.source_id={id}").scalar::<u64>().await?.is_none() ||
                        db::query!("SELECT account_id FROM posting_accounts WHERE purpose={fund} AND split_part(purpose,':',1) IN ('bank','cash') FOR SHARE").scalar::<u64>().await?.is_none(){
                        invalid!(status=>lang::get!("Check payroll amounts, period and approval status."));
                    }
                    let (paid,count)=db::query!("SELECT coalesce(sum(amount),0),count(*) FROM payroll_payments p
                        JOIN treasury_vouchers v ON v.id=p.voucher_id WHERE p.run_id={id}")
                        .select_as::<(Decimal,i64)>().await?.pop().ok_or_else(||laravel::abort(500))?;
                    let outstanding=&net-&paid;
                    let amount=payment.unwrap_or_else(||outstanding.clone());
                    if amount>outstanding || amount<=Decimal::default() || (!parts && amount!=net) ||
                        (parts && expected_paid.as_ref()!=Some(&paid)){
                        invalid!(status=>lang::get!("Check the amount and refresh the outstanding payroll balance."));
                    }
                    let complete=amount==outstanding;
                    let reference=if parts {format!("PAY-{period}-{}",count+1)}else{format!("PAY-{period}")};
                    let Some(voucher)=db::query!("INSERT INTO treasury_vouchers(reference,kind,fund,amount,entry_date,description,actor_id)
                        VALUES({reference},'expense',{fund},{amount},{date},{reference},{who}) ON CONFLICT DO NOTHING RETURNING id").scalar::<u64>().await? else{
                        invalid!(status=>lang::get!("Check payroll amounts, period and approval status."));
                    };
                    let mut entry=posting::Entry::default();
                    entry.pair("wages_due",&fund,amount);
                    entry.post("voucher",voucher,who,date).await?;
                    db::query!("INSERT INTO payroll_payments(run_id,voucher_id) VALUES({id},{voucher})").insert().await?;
                    if complete {
                        db::query!("UPDATE payroll_runs SET state='paid',voucher_id={voucher} WHERE id={id}").update().await?;
                    }
                }
                _=>invalid!(status=>lang::get!("Check payroll amounts, period and approval status.")),
            }
            audit(who,&action,id).await
        }).await?;
        Ok(Redirect::to(URL))
    }
}
