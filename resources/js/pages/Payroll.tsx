import D from 'decimal.js';
import PageHeader from '../components/erp/PageHeader';
import { Form, Head, usePage } from '@inertiajs/react';
import { useState } from 'react';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';
import { cardClass, fieldClass } from '../components/erp/styles';
import { primaryButton, secondaryButton } from '../components/public/buttons';
import type { SharedProps } from '../types';

const amounts = ['base', 'allowance', 'extra', 'benefit', 'deduction', 'advance', 'withholding'] as const;
type Slip = Record<(typeof amounts)[number], string> & {
    run_id: number;
    employee_id: number;
    employee_name: string;
    department: string;
    job_title: string;
    period: string;
    state: string;
    net: string;
    pay_mode: string;
    regular_minutes: number | null;
    overtime_minutes: number | null;
};
type Props = {
    members?: [number, string, string, string, string, string, string][];
    history?: [number, string, string, string, number][];
    details?: {
        id: number;
        mode: string;
        hourly: string;
        overtime: string;
        installments: boolean;
        accrued: string | null;
        paid: string;
        payments: [number, string, string][] | null;
    }[];
    rules?: [string, string | null, string][];
    schedule?: string;
    leave_unit?: string;
    workday?: string;
    contracts?: [number, number | null, string, string | null, number][];
    users?: [number, string][];
    days?: [number, string, string, string, number, number, string, number][];
    runs?: [number, string, string, string, number | null, number | null][];
    funds?: [string, string][];
    lines: Slip[];
    today?: string;
    enabled?: boolean;
    payroll?: boolean;
};
const panel = `${cardClass} space-y-4 p-5`;
const grid = 'grid items-end gap-4 sm:grid-cols-2 lg:grid-cols-3';
const url = '/employees/payroll';
export default function Payroll({
    members,
    contracts = [],
    history = [],
    details = [],
    rules = [],
    schedule = 'daily',
    leave_unit = 'day',
    workday = '0',
    days = [],
    runs = [],
    funds = [],
    users = [],
    today = '',
    enabled,
    payroll,
    lines,
}: Props) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const { permissions, errors } = usePage<SharedProps>().props;
    const edit = permissions.includes('employees.update');
    const prepare = permissions.includes('employees.payroll');
    const approve = permissions.includes('employees.approve');
    const title = members
        ? t('العقود والحضور والرواتب', 'Contracts, attendance and payroll')
        : t('قسائم راتبي', 'My payslips');
    const [id, setId] = useState(members?.[0]?.[0]);
    const [month, setMonth] = useState(today.slice(0, 7));
    const [day, setDay] = useState(today);
    const member = members?.find(([key]) => key === id);
    const contract = contracts.find(([key]) => key === id);
    const [start, setStart] = useState('08:00');
    const shifts = schedule === 'shifts';
    const existing = days.find(
        ([key, date, , , , , time]) => key === id && date === day && time === (shifts ? start : '00:00'),
    );
    const period = month + '-01';
    const line = lines.find((r) => r.employee_id === id && r.period === period);
    const state = runs.find(([, date]) => date === period)?.[2] ?? 'draft';
    const runInfo = new Map(details.map((detail) => [detail.id, detail]));
    const currentRun = runs.find(([, date]) => date === period);
    const info = currentRun && runInfo.get(currentRun[0]);
    const policy = (key: string) => rules.find(([k, , date]) => k === key && date.slice(0, 7) <= month)?.[1];
    const mode = info?.mode ?? policy('payroll_mode') ?? 'manual';
    const hourly = info?.hourly ?? policy('payroll_hour_rate') ?? '0';
    const extraRate = info?.overtime ?? policy('payroll_extra_rate') ?? '0';
    const labels = {
        base: t('الأساسي', 'Basic pay'),
        allowance: t('البدلات', 'Allowances'),
        extra: t('الإضافي', 'Overtime pay'),
        benefit: t('نهاية الخدمة', 'End of service'),
        deduction: t('الخصومات', 'Deductions'),
        advance: t('سداد السلف', 'Advance recovery'),
        withholding: t('الاستقطاعات', 'Withholdings'),
    };
    const states: Record<string, string> = {
        draft: t('مسودة', 'Draft'),
        review: t('قيد المراجعة', 'In review'),
        approved: t('معتمد', 'Approved'),
        paid: t('مصروف', 'Paid'),
    };
    const attendance: Record<string, string> = {
        present: t('حضور', 'Present'),
        absent: t('غياب', 'Absent'),
        leave: t('إجازة', 'Leave'),
    };
    const employee = <input type="hidden" name="employee_id" value={id} />;
    const actions: Record<string, string> = {
        review: t('إرسال للمراجعة', 'Submit for review'),
        draft: t('إعادة للمسودة', 'Return to draft'),
        approve: t('اعتماد وإصدار القسائم', 'Approve and issue slips'),
        pay: t('تسجيل الصرف', 'Record payment'),
    };
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <section className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader
                    backHref={members ? '/employees' : '/dashboard'}
                    backLabel={members ? t('الموظفون', 'Employees') : t('لوحة التحكم', 'Dashboard')}
                    title={title}
                />
                {Object.values(errors).map((error, i) => (
                    <p key={i} role="alert" className="text-red-600">
                        {String(error)}
                    </p>
                ))}
                {members && (
                    <div className="space-y-5 print:hidden">
                        {!member ? (
                            <p>
                                {t('أضف موظفًا أولًا من صفحة الموظفين.', 'Add an employee on the Employees page first.')}
                            </p>
                        ) : (
                            <>
                                <section className={panel}>
                                    <label>
                                        {t('الموظف', 'Employee')}
                                        <select
                                            className={fieldClass}
                                            value={id}
                                            onChange={(e) => setId(Number(e.target.value))}
                                        >
                                            {members.map(([key, name, dept, job]) => (
                                                <option key={key} value={key}>
                                                    #{key} · {name} · {dept} · {job}
                                                </option>
                                            ))}
                                        </select>
                                    </label>
                                    <p>
                                        {member[5] || t('لا يوجد عقد', 'No contract')} ·{' '}
                                        {t('رصيد الإجازات بالأيام', 'Leave days remaining')}: {member[6]}
                                    </p>
                                    {history
                                        .filter(([key]) => key === id)
                                        .map(([, number, from, to, days]) => (
                                            <p key={number} className="text-sm text-muted">
                                                {t('عقد سابق', 'Past contract')} <bdi>{number}</bdi> ·{' '}
                                                <bdi dir="ltr">
                                                    {from} – {to}
                                                </bdi>{' '}
                                                · {days} {t('يوم إجازة', 'leave days')}
                                            </p>
                                        ))}
                                    {contract && edit && (
                                        <p className="text-sm text-muted">
                                            {t(
                                                'للتجديد احفظ نهاية العقد أولًا، ثم أدخل رقمًا جديدًا وتاريخ بدء لاحقًا.',
                                                'For a renewal, save the end date first, then enter a new number and a later start date.',
                                            )}
                                        </p>
                                    )}
                                    {edit && (
                                        <Form
                                            key={`contract${id}`}
                                            action="/employees/contracts"
                                            method="post"
                                            className={grid}
                                        >
                                            {employee}
                                            <label>
                                                {t('رقم العقد', 'Contract number')}
                                                <input
                                                    className={fieldClass}
                                                    name="contract"
                                                    required
                                                    defaultValue={member[5]}
                                                />
                                            </label>
                                            <label>
                                                {t('بداية العقد', 'Contract start')}
                                                <input
                                                    type="date"
                                                    className={fieldClass}
                                                    name="starts"
                                                    required
                                                    defaultValue={contract?.[2] ?? today}
                                                />
                                            </label>
                                            <label>
                                                {t('النهاية (اختياري)', 'End (optional)')}
                                                <input
                                                    type="date"
                                                    className={fieldClass}
                                                    name="ends"
                                                    defaultValue={contract?.[3] ?? ''}
                                                />
                                            </label>
                                            <label>
                                                {t('إجمالي أيام الإجازة', 'Total leave entitlement')}
                                                <input
                                                    name="leave_days"
                                                    className={fieldClass}
                                                    type="number"
                                                    required
                                                    min="0"
                                                    defaultValue={contract?.[4] ?? 0}
                                                />
                                            </label>
                                            {!!users.length && (
                                                <label>
                                                    {t('حساب استلام القسائم', 'Payslip recipient')}
                                                    <select
                                                        name="user_id"
                                                        className={fieldClass}
                                                        defaultValue={contract?.[1] ?? ''}
                                                    >
                                                        <option value="">{t('غير مرتبط', 'Unlinked')}</option>
                                                        {users.map(([key, name]) => (
                                                            <option key={key} value={key}>
                                                                #{key} · {name}
                                                            </option>
                                                        ))}
                                                    </select>
                                                </label>
                                            )}
                                            <button className={primaryButton}>{t('حفظ العقد', 'Save contract')}</button>
                                        </Form>
                                    )}
                                </section>
                                {contract && (
                                    <section className={panel}>
                                        <h2 className="text-xl font-semibold">
                                            {t('الحضور والإجازات', 'Attendance and leave')}
                                        </h2>
                                        {edit && (
                                            <Form action="/employees/attendance" method="post" className={grid}>
                                                {employee}
                                                <label>
                                                    {t('اليوم', 'Date')}
                                                    <input
                                                        type="date"
                                                        required
                                                        name="work_date"
                                                        value={day}
                                                        onChange={(e) => setDay(e.target.value)}
                                                        className={fieldClass}
                                                    />
                                                </label>
                                                {shifts && (
                                                    <label>
                                                        {t('بداية الوردية', 'Shift start')}
                                                        <input
                                                            name="start_time"
                                                            type="time"
                                                            required
                                                            className={fieldClass}
                                                            value={start}
                                                            onChange={(e) => setStart(e.target.value)}
                                                        />
                                                    </label>
                                                )}
                                                <div className="contents" key={`${id}-${day}-${start}`}>
                                                    {leave_unit !== 'day' && (
                                                        <label>
                                                            {t('دقائق الإجازة فقط', 'Leave minutes only')} ·{' '}
                                                            {leave_unit === 'hour'
                                                                ? t('بالساعة', 'Hourly')
                                                                : t('نصف يوم', 'Half day')}
                                                            <input
                                                                name="leave_minutes"
                                                                type="number"
                                                                min={1}
                                                                max={Number(workday) || 1440}
                                                                defaultValue={
                                                                    existing?.[3] === 'leave' ? existing[7] : undefined
                                                                }
                                                                placeholder={t('فارغ ليوم كامل', 'Blank for full day')}
                                                                className={fieldClass}
                                                            />
                                                        </label>
                                                    )}
                                                    <label>
                                                        {t('الوردية', 'Shift')}
                                                        <input
                                                            name="shift_name"
                                                            required
                                                            className={fieldClass}
                                                            defaultValue={existing?.[2]}
                                                        />
                                                    </label>
                                                    <label>
                                                        {t('الحالة', 'Status')}
                                                        <select
                                                            name="state"
                                                            className={fieldClass}
                                                            defaultValue={existing?.[3]}
                                                        >
                                                            {Object.entries(attendance).map(([key, label]) => (
                                                                <option key={key} value={key}>
                                                                    {label}
                                                                </option>
                                                            ))}
                                                        </select>
                                                    </label>
                                                    <label>
                                                        {t('دقائق العمل الإجمالية', 'Total minutes')}
                                                        <input
                                                            name="minutes"
                                                            className={fieldClass}
                                                            type="number"
                                                            min="0"
                                                            max="1440"
                                                            required
                                                            defaultValue={existing?.[4] ?? 0}
                                                        />
                                                    </label>
                                                    <label>
                                                        {t('منها إضافي بالدقائق', 'Overtime minutes included')}
                                                        <input
                                                            name="extra_minutes"
                                                            className={fieldClass}
                                                            type="number"
                                                            min="0"
                                                            max="1440"
                                                            required
                                                            defaultValue={existing?.[5] ?? 0}
                                                        />
                                                    </label>
                                                </div>
                                                <button className={primaryButton}>{t('حفظ اليوم', 'Save day')}</button>
                                            </Form>
                                        )}
                                        {days
                                            .filter(([key]) => key === id)
                                            .map(([, date, shift, s, m, x, time, duration]) => (
                                                <p key={date + time}>
                                                    {date} {shifts && time} · {shift} · {attendance[s]} ·{' '}
                                                    {s === 'leave' && duration < 1440 ? duration : m}{' '}
                                                    {t('دقيقة، منها إضافي', 'minutes, overtime')}: {x}
                                                </p>
                                            ))}
                                    </section>
                                )}
                                {payroll && (
                                    <section className={panel}>
                                        <h2 className="text-xl font-semibold">
                                            {t('مسير الراتب الشهري', 'Monthly payroll')} · OMR
                                        </h2>
                                        {!enabled && (
                                            <p>
                                                {t(
                                                    'الترحيل والصرف معلقان. الاعتماد يصدر القسائم دون قيد أو صرف.',
                                                    'Posting and payment are disabled. Approval issues slips only.',
                                                )}
                                            </p>
                                        )}
                                        <label>
                                            {t('الشهر', 'Month')}
                                            <input
                                                className={fieldClass}
                                                type="month"
                                                value={month}
                                                onChange={(e) => setMonth(e.target.value)}
                                            />
                                        </label>
                                        {!contract ? (
                                            <p>{t('احفظ عقد الموظف أولًا.', 'Save the contract first.')}</p>
                                        ) : (
                                            prepare &&
                                            state === 'draft' && (
                                                <>
                                                    <p>
                                                        {mode === 'manual' ? (
                                                            t(
                                                                'أدخل المبالغ المعتمدة يدويًا.',
                                                                'Enter approved amounts manually.',
                                                            )
                                                        ) : (
                                                            <>
                                                                {mode === 'attendance'
                                                                    ? t(
                                                                          'يُحسب الأساسي من ساعات العمل العادية بسعر',
                                                                          'Regular hours calculated at',
                                                                      ) +
                                                                      ' ' +
                                                                      hourly
                                                                    : t('الأساسي يدوي', 'Manual base')}{' '}
                                                                ·{' '}
                                                                {t(
                                                                    'الإضافي من الحضور بسعر',
                                                                    'Overtime from attendance at',
                                                                )}{' '}
                                                                {extraRate} {t('ر.ع للساعة', 'OMR/hour')}
                                                            </>
                                                        )}
                                                    </p>
                                                    <Form
                                                        key={`${id}:${period}`}
                                                        action={url}
                                                        method="post"
                                                        className={grid}
                                                    >
                                                        {employee}
                                                        <input type="hidden" name="period" value={period} />
                                                        {amounts.map((k) =>
                                                            (mode === 'attendance' && k === 'base') ||
                                                            (mode !== 'manual' && k === 'extra') ? (
                                                                <input key={k} type="hidden" name={k} value="0" />
                                                            ) : (
                                                                <label key={k}>
                                                                    {labels[k]}
                                                                    <input
                                                                        required
                                                                        type="number"
                                                                        min="0"
                                                                        step="0.001"
                                                                        name={k}
                                                                        className={fieldClass}
                                                                        defaultValue={
                                                                            line?.[k] ??
                                                                            (k === 'base' ? member[4] : '0.000')
                                                                        }
                                                                    />
                                                                </label>
                                                            ),
                                                        )}
                                                        <button className={primaryButton}>
                                                            {t('حفظ بند الراتب', 'Save payroll line')}
                                                        </button>
                                                    </Form>
                                                </>
                                            )
                                        )}
                                        {runs.map(([run, date, status, total, voucher, journal]) => (
                                            <div
                                                id={`run-${run}`}
                                                className="scroll-mt-24 space-y-3 border-t border-line pt-4"
                                                key={run}
                                            >
                                                <strong>
                                                    {date.slice(0, 7)} · {states[status]} ·{' '}
                                                    {lines.filter((l) => l.run_id === run).length} {t('قسائم', 'slips')}{' '}
                                                    · {total} OMR
                                                </strong>
                                                {runInfo.get(run)?.accrued && (
                                                    <p>
                                                        {t('تاريخ الاستحقاق', 'Accrual date')}{' '}
                                                        {runInfo.get(run)?.accrued}
                                                    </p>
                                                )}
                                                {runInfo.get(run)?.installments && (
                                                    <div className="space-y-1">
                                                        {runInfo.get(run)?.payments?.map(([v, day, amount]) => (
                                                            <p key={v}>
                                                                {t('دفعة', 'Payment')} #{v} · {day} · {amount} OMR
                                                            </p>
                                                        ))}
                                                        <p>
                                                            {t('المتبقي', 'Outstanding')}{' '}
                                                            <bdi>
                                                                {new D(total)
                                                                    .minus(runInfo.get(run)?.paid ?? 0)
                                                                    .toFixed(3)}{' '}
                                                                OMR
                                                            </bdi>
                                                        </p>
                                                    </div>
                                                )}
                                                {journal && (
                                                    <p>
                                                        {t('قيد', 'Journal')} #{journal}{' '}
                                                        {voucher && `${t('سند', 'Voucher')} #${voucher}`}
                                                    </p>
                                                )}
                                                {approve &&
                                                    (status === 'draft' ||
                                                        status === 'review' ||
                                                        (status === 'approved' && journal && funds.length > 0)) && (
                                                        <Form
                                                            action={`${url}/review`}
                                                            method="post"
                                                            className="flex flex-wrap gap-3"
                                                            onBefore={() =>
                                                                window.confirm(
                                                                    t(
                                                                        'تطبيق الإجراء على كامل مسير الشهر؟',
                                                                        'Apply to the entire monthly run?',
                                                                    ),
                                                                )
                                                            }
                                                        >
                                                            <input type="hidden" name="run_id" value={run} />
                                                            {status === 'review' && (
                                                                <label>
                                                                    {t(
                                                                        'تاريخ الاستحقاق في شهر المسير',
                                                                        'Accrual date within payroll month',
                                                                    )}
                                                                    <input
                                                                        name="accrued_on"
                                                                        type="date"
                                                                        min={date}
                                                                        defaultValue={date}
                                                                        required
                                                                        className={fieldClass}
                                                                    />
                                                                </label>
                                                            )}
                                                            {status === 'approved' &&
                                                                runInfo.get(run)?.installments && (
                                                                    <label key={runInfo.get(run)?.paid}>
                                                                        {t('مبلغ الدفعة', 'Payment amount')}
                                                                        <input
                                                                            type="hidden"
                                                                            name="expected_paid"
                                                                            value={runInfo.get(run)?.paid}
                                                                        />
                                                                        <input
                                                                            name="payment"
                                                                            type="number"
                                                                            min="0.001"
                                                                            step="0.001"
                                                                            max={new D(total)
                                                                                .minus(runInfo.get(run)?.paid ?? 0)
                                                                                .toFixed(3)}
                                                                            required
                                                                            className={fieldClass}
                                                                        />
                                                                    </label>
                                                                )}
                                                            {status === 'approved' && (
                                                                <select className={fieldClass} name="fund" required>
                                                                    <option value="">
                                                                        {t('حساب الصرف', 'Payment account')}
                                                                    </option>
                                                                    {funds.map(([k, name]) => (
                                                                        <option value={k} key={k}>
                                                                            {name}
                                                                        </option>
                                                                    ))}
                                                                </select>
                                                            )}
                                                            {(status === 'draft'
                                                                ? ['review']
                                                                : status === 'review'
                                                                  ? ['draft', 'approve']
                                                                  : ['pay']
                                                            ).map((a) => (
                                                                <button
                                                                    className={secondaryButton}
                                                                    key={a}
                                                                    name="action"
                                                                    value={a}
                                                                >
                                                                    {actions[a]}
                                                                </button>
                                                            ))}
                                                        </Form>
                                                    )}
                                            </div>
                                        ))}
                                    </section>
                                )}
                            </>
                        )}
                    </div>
                )}
                {!members && !lines.length && (
                    <p>{t('لا توجد قسائم معتمدة لهذا الحساب.', 'No approved payslips for this account.')}</p>
                )}
                {lines.map((l) => (
                    <article key={`${l.run_id}:${l.employee_id}`} className={`${panel} break-inside-avoid`}>
                        <h2 className="text-lg font-semibold">
                            {l.employee_name} · {l.period.slice(0, 7)} · {states[l.state]}
                        </h2>
                        <p>
                            {l.department} · {l.job_title}
                        </p>
                        {l.pay_mode !== 'manual' && (
                            <p>
                                {t('دقائق عادية', 'Regular minutes')} {l.regular_minutes} ·{' '}
                                {t('دقائق إضافية', 'Overtime minutes')} {l.overtime_minutes}
                            </p>
                        )}
                        <dl className={grid}>
                            {amounts.map((k) => (
                                <div key={k}>
                                    <dt className="text-sm text-muted">{labels[k]}</dt>
                                    <dd>{l[k]}</dd>
                                </div>
                            ))}
                        </dl>
                        <strong className="block">
                            {t('الصافي', 'Net pay')} · {l.net} OMR
                        </strong>
                    </article>
                ))}
                {!members && !!lines.length && (
                    <button onClick={() => window.print()} className={`${secondaryButton} print:hidden`}>
                        {t('طباعة القسائم', 'Print payslips')}
                    </button>
                )}
            </section>
        </PublicLayout>
    );
}
