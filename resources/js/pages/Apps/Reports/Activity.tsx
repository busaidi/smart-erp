import PageHeader from '../../../components/erp/PageHeader';
import { Head, Link } from '@inertiajs/react';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { cardClass, fieldClass, tdClass, thClass } from '../../../components/erp/styles';
import { primaryButton } from '../../../components/public/buttons';

type Options = [number, string][];
type Row = { metric: string; label?: string; amount: string; previous: string | null };
type Props = {
    today: string;
    filters: {
        from: string;
        as_of: string;
        compare: string;
        idle: string;
        to: string;
        warehouse: number | null;
        branch: number | null;
        party: number | null;
    };
    report: { prior: string; prior_end: string; estimated: boolean; rows: Row[]; totals: Row[]; count: number };
    branches: Options;
    warehouses: Options;
    parties: Options;
    page: number;
    export: string | null;
};
export default function Activity({ today, filters, report, branches, warehouses, parties, page, export: mode }: Props) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const title = t('حركة النشاط ومقارنة الفترات', 'Activity and period comparison');
    const labels: Record<string, string> = {
        delivery: t('التسليم بسعر الأمر', 'Delivery at order price'),
        revenue: t('إيراد المبيعات المرحّل', 'Posted sales revenue'),
        receipt: t('المقبوضات', 'Collections'),
        cash: t('صافي التدفق النقدي', 'Net cash flow'),
        customer: t('مجمل الربح حسب العميل', 'Gross profit by customer'),
        product: t('مجمل الربح حسب الصنف', 'Gross profit by product'),
        turnover: t('دوران المخزون بالوحدات', 'Unit turnover'),
        idle: t('وحدات راكدة', 'Idle units'),
        due: t('ذمم العملاء (أيام التأخير)', 'Receivables (days overdue)'),
        payable: t('ذمم الموردين (أيام التأخير)', 'Payables (days overdue)'),
    };
    const options = [
        ['branch', t('الفرع', 'Branch'), branches],
        ['warehouse', t('المستودع', 'Warehouse'), warehouses],
        ['party', t('الجهة', 'Party'), parties],
    ] as const;
    const url = '/reports/activity';
    const params = new URLSearchParams();
    for (const [k, v] of Object.entries(filters)) if (v !== null) params.set(k, String(v));
    const base = `${url}?${params}`;
    const all = t('الكل', 'All');
    const scope = options
        .map(([k, label, choices]) => `${label}: ${choices.find(([id]) => id === filters[k])?.[1] ?? all}`)
        .join(' · ');
    const period = `${filters.from} – ${filters.to} · ${t('المقارنة من', 'Compare from')} ${report.prior} – ${report.prior_end} · OMR`;
    const header = [t('المؤشر', 'Metric'), t('المصدر', 'Source'), t('الحالي', 'Current'), t('السابق', 'Previous')];
    const note =
        t('الذمم المفتوحة بتاريخ', 'Open balances as of') +
        ' ' +
        filters.as_of +
        (report.estimated
            ? t(
                  ' · تقدير يتضمن تخصيصات سابقة دون تاريخ تسجيل، وفق تاريخ سند الدفع.',
                  ' · Estimate includes legacy allocations dated by voucher date.',
              )
            : '') +
        ' · ' +
        (filters.idle === 'sale'
            ? t('الركود حسب المبيعات', 'Idle by sales')
            : t('الركود حسب الحركة', 'Idle by movement')) +
        ' · ' +
        t(
            'تُستبعد السندات عند تحديد موقع، ومؤشرات المخزون عند تحديد جهة.',
            'Location filters exclude vouchers. Party filters exclude stock metrics.',
        );
    const rows = [...report.totals, ...report.rows].map((r) => [
        labels[r.metric],
        r.label ?? t('الإجمالي', 'Total'),
        r.amount,
        r.previous ?? '—',
    ]);
    async function save() {
        const { default: write } = await import('write-excel-file/browser');
        const data = [[title], [period], [scope], [note], header, ...rows];
        await write(
            data.map((row) =>
                row.map((value, i) =>
                    i >= 2 && /^-?\d+(\.\d+)?$/.test(value) && value.length < 16
                        ? { value: Number(value), type: Number, format: '0.000' }
                        : { value, type: String },
                ),
            ),
        ).toFile('activity.xlsx');
    }
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <section className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader backHref="/reports" backLabel={t('التقارير', 'Reports')} title={title} />
                <form action={url} className={`${cardClass} grid items-end gap-4 p-5 sm:grid-cols-3 print:hidden`}>
                    {(['from', 'to'] as const).map((k) => (
                        <label key={k}>
                            {k === 'from' ? t('من', 'From') : t('إلى', 'To')}
                            <input
                                type="date"
                                required
                                name={k}
                                max={today}
                                defaultValue={filters[k]}
                                className={fieldClass}
                            />
                        </label>
                    ))}
                    <label>
                        {t('تاريخ أعمار الذمم', 'Age balances as of')}
                        <input
                            type="date"
                            name="as_of"
                            max={today}
                            defaultValue={filters.as_of}
                            required
                            className={fieldClass}
                        />
                    </label>
                    <label>
                        {t('المقارنة', 'Comparison')}
                        <select name="compare" className={fieldClass} defaultValue={filters.compare}>
                            <option value="previous">{t('الفترة السابقة', 'Previous period')}</option>
                            <option value="annual">{t('الفترة نفسها من العام الماضي', 'Same period last year')}</option>
                        </select>
                    </label>
                    <label>
                        {t('الركود حسب', 'Idle by')}
                        <select name="idle" className={fieldClass} defaultValue={filters.idle}>
                            <option value="movement">{t('أي حركة', 'Any movement')}</option>
                            <option value="sale">{t('المبيعات', 'Sales')}</option>
                        </select>
                    </label>
                    {options.map(([k, label, choices]) => (
                        <label key={k}>
                            {label}
                            <select className={fieldClass} name={k} defaultValue={filters[k] ?? ''}>
                                <option value="">{all}</option>
                                {choices.map(([id, name]) => (
                                    <option key={id} value={id}>
                                        {name}
                                    </option>
                                ))}
                            </select>
                        </label>
                    ))}
                    <button className={`${primaryButton} min-h-11`}>{t('تطبيق', 'Apply')}</button>
                </form>
                <div className="flex flex-wrap gap-3 text-sm">
                    <span>
                        {t('الفترة', 'Period')}:{' '}
                        <bdi dir="ltr">
                            {filters.from} – {filters.to}
                        </bdi>
                    </span>
                    <span>
                        {t('المقارنة من', 'Compare from')}:{' '}
                        <bdi dir="ltr">
                            {report.prior} – {report.prior_end}
                        </bdi>
                    </span>
                    <span>OMR</span>
                </div>
                <p>{scope}</p>
                <p className="text-sm">{note}</p>
                <nav className="flex flex-wrap gap-5 underline print:hidden">
                    {mode === 'xlsx' ? (
                        <button onClick={save}>{t('تنزيل Excel', 'Download Excel')}</button>
                    ) : (
                        <Link href={`${base}&export=xlsx`}>{t('تجهيز Excel', 'Prepare Excel')}</Link>
                    )}
                    {mode === 'print' ? (
                        <button onClick={() => window.print()}>{t('طباعة أو حفظ PDF', 'Print or save PDF')}</button>
                    ) : (
                        <Link href={`${base}&export=print`}>{t('معاينة الطباعة وPDF', 'Print and PDF preview')}</Link>
                    )}
                    {mode && <Link href={base}>{t('العودة', 'Back')}</Link>}
                    {!mode && page > 1 && <Link href={`${base}&page=${page - 1}`}>{t('السابق', 'Previous')}</Link>}
                    {!mode && page * 50 < report.count && (
                        <Link href={`${base}&page=${page + 1}`}>{t('التالي', 'Next')}</Link>
                    )}
                </nav>
                <div className={`${cardClass} overflow-x-auto print:overflow-visible`}>
                    <table className="w-full text-start">
                        <thead>
                            <tr>
                                {header.map((h) => (
                                    <th key={h} className={thClass}>
                                        {h}
                                    </th>
                                ))}
                            </tr>
                        </thead>
                        <tbody>
                            {rows.map((row, i) => (
                                <tr key={i} className={i < report.totals.length ? 'bg-soft font-bold' : ''}>
                                    {row.map((v, j) => (
                                        <td className={tdClass} key={j}>
                                            <bdi>{v}</bdi>
                                        </td>
                                    ))}
                                </tr>
                            ))}
                        </tbody>
                    </table>
                    {!rows.length && (
                        <p className="p-5">{t('لا توجد حركة لهذه الفترة.', 'No activity in this period.')}</p>
                    )}
                </div>
            </section>
        </PublicLayout>
    );
}
