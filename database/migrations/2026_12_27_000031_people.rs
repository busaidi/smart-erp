use laravel::db::{self, Transaction};
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE contract_history(
        employee_id bigint NOT NULL REFERENCES employment(employee_id),user_id bigint REFERENCES users(id),
        contract varchar(90) PRIMARY KEY,starts date NOT NULL,ends date NOT NULL CHECK(ends>=starts),
        leave_days integer NOT NULL CHECK(leave_days>=0), archived_at timestamptz NOT NULL DEFAULT now())"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "CREATE VIEW contract_periods AS
        SELECT employee_id,user_id,contract,starts,ends,leave_days FROM employment
        UNION ALL SELECT employee_id,user_id,contract,starts,ends,leave_days FROM contract_history"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "ALTER TABLE attendance DROP CONSTRAINT attendance_pkey,
        ADD shift_start integer NOT NULL DEFAULT 0 CHECK(shift_start BETWEEN 0 AND 1439),
        ADD duration integer NOT NULL DEFAULT 1440 CHECK(duration BETWEEN 1 AND 1440),
        ADD leave_units numeric(12,9) NOT NULL DEFAULT 0 CHECK(leave_units BETWEEN 0 AND 1),
        ADD PRIMARY KEY(employee_id,work_date,shift_start)"
    )
    .statement()
    .await?;
    db::query!(tx, "UPDATE attendance SET leave_units=1 WHERE state='leave'")
        .update()
        .await?;
    db::query!(
        tx,
        "ALTER TABLE payroll_runs
        ADD pay_mode text NOT NULL DEFAULT 'manual' CHECK(pay_mode IN ('manual','attendance','mixed')),
        ADD hourly numeric(16,3) NOT NULL DEFAULT 0, ADD overtime numeric(16,3) NOT NULL DEFAULT 0,
        ADD installments boolean NOT NULL DEFAULT false,
        ADD accrued_on date"
    )
    .statement()
    .await?;
    db::query!(
        tx,
        "ALTER TABLE payslips ADD regular_minutes integer, ADD overtime_minutes integer,
        ADD contracts_snapshot jsonb"
    )
    .statement()
    .await?;
    db::query!(tx,"CREATE TABLE payroll_payments(
        run_id bigint NOT NULL REFERENCES payroll_runs(id),voucher_id bigint PRIMARY KEY REFERENCES treasury_vouchers(id))").statement().await?;
    db::query!(
        tx,
        "INSERT INTO payroll_payments SELECT id,voucher_id FROM payroll_runs WHERE voucher_id IS NOT NULL"
    )
    .insert()
    .await?;
    db::query!(tx, "CREATE INDEX payments_by_run ON payroll_payments(run_id)")
        .statement()
        .await?;
    Ok(())
}
