use laravel::db::{self,Transaction};

pub async fn migrate(tx:&mut Transaction<'_>)->laravel::Result<()>{
    db::query!(tx,"CREATE TABLE employment(employee_id bigint PRIMARY KEY REFERENCES employees(id),
        user_id bigint UNIQUE REFERENCES users(id),contract varchar(90) UNIQUE NOT NULL,
        starts date NOT NULL,ends date CHECK(ends>=starts),leave_days integer NOT NULL CHECK(leave_days>=0))").statement().await?;
    db::query!(tx,"CREATE TABLE attendance(employee_id bigint REFERENCES employment(employee_id),work_date date,
        shift_name varchar(80) NOT NULL,state text NOT NULL CHECK(state IN ('present','absent','leave')),
        minutes integer NOT NULL CHECK(minutes BETWEEN 0 AND 1440),extra_minutes integer NOT NULL CHECK(extra_minutes BETWEEN 0 AND minutes),
        PRIMARY KEY(employee_id,work_date))").statement().await?;
    db::query!(tx,"CREATE TABLE payroll_runs(id bigserial PRIMARY KEY,period date UNIQUE NOT NULL CHECK(extract(day from period)=1),
        state text NOT NULL DEFAULT 'draft' CHECK(state IN ('draft','review','approved','paid')),
        reviewer bigint REFERENCES users(id),approver bigint REFERENCES users(id),voucher_id bigint UNIQUE REFERENCES treasury_vouchers(id))").statement().await?;
    db::query!(tx,"CREATE TABLE payslips(run_id bigint REFERENCES payroll_runs(id),employee_id bigint REFERENCES employment(employee_id),
        owner_id bigint REFERENCES users(id),employee_name text NOT NULL,department text NOT NULL,job_title text NOT NULL,
        base numeric(15,3) NOT NULL,allowance numeric(15,3) NOT NULL,extra numeric(15,3) NOT NULL,benefit numeric(15,3) NOT NULL,
        deduction numeric(15,3) NOT NULL,advance numeric(15,3) NOT NULL,withholding numeric(15,3) NOT NULL,
        net numeric(16,3) GENERATED ALWAYS AS (base+allowance+extra+benefit-deduction-advance-withholding) STORED,
        CHECK(least(base,allowance,extra,benefit,deduction,advance,withholding)>=0 AND net>=0),
        PRIMARY KEY(run_id,employee_id))").statement().await?;
    Ok(())
}
