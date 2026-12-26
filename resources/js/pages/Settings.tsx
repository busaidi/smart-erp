import PageHeader from '../components/erp/PageHeader';
import { Form, Head, Link, usePage } from '@inertiajs/react';
import { useState } from 'react';
import { cardClass, fieldClass } from '../components/erp/styles';
import { primaryButton } from '../components/public/buttons';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';
import type { SharedProps } from '../types';

type Props = {
    company?: { name: string; tax_number: string | null; tax_rate: string | null; currency: string; country: string };
    branches?: string[];
    periods: [number, number, boolean, string][];
    accounts?: { id: number; code: string; name: string; kind: string }[];
    mappings?: [string, number][];
    purposes?: [string, string][];
};
const panel = `${cardClass} space-y-5 p-6`;
const title = 'text-lg font-semibold';
const label = 'flex flex-col gap-2 text-sm';

export default function Settings({ company, branches, periods, accounts = [], mappings = [], purposes = [] }: Props) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const { errors } = usePage<SharedProps>().props;
    const [purpose, setPurpose] = useState(purposes[0]?.[0] ?? '');
    const kind = purpose.startsWith('additional_') ? 'asset' : purposes.find(([key]) => key === purpose)?.[1];
    const names: Record<string, string> = {
        receivable: t('ذمم العملاء', 'Receivables'),
        payable: t('ذمم الموردين', 'Payables'),
        inventory: t('المخزون', 'Inventory'),
        sales: t('إيراد المبيعات', 'Sales revenue'),
        cost: t('تكلفة المبيعات', 'Cost of sales'),
        cash: t('الصندوق', 'Cash'),
        bank: t('البنك', 'Bank'),
        input_tax: t('ضريبة المدخلات', 'Input tax'),
        output_tax: t('ضريبة المخرجات', 'Output tax'),
        received_unbilled: t('بضاعة مستلمة غير مفوترة', 'Goods received, not invoiced'),
        deferred: t('الإيراد المؤجل', 'Deferred revenue'),
        unbilled: t('ذمم غير مفوترة', 'Unbilled receivables'),
        variance: t('فرق سعر الشراء', 'Purchase price variance'),
        expense: t('المصروفات', 'Expenses'),
        freight: t('شحن وجمارك مستحقة', 'Accrued freight and duties'),
        adjustment: t('فروق الجرد', 'Stock adjustments'),
        wages: t('مصروف الرواتب', 'Payroll expense'),
        wages_due: t('رواتب مستحقة', 'Payroll payable'),
        staff_advances: t('سلف الموظفين', 'Staff advances'),
        withholding: t('استقطاعات مستحقة', 'Withholdings payable'),
    };
    const heading = company ? t('إعدادات الشركة', 'Company settings') : t('الفترات المالية', 'Fiscal periods');
    const periodName = (m: number) => (m === 0 ? t('السنة كاملة', 'Full year') : String(m).padStart(2, '0'));
    return (
        <PublicLayout workspace>
            <Head title={heading} />
            <div className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader
                    backHref={company ? '/admin' : '/dashboard'}
                    backLabel={t('رجوع', 'Back')}
                    title={heading}
                />
                {Object.keys(errors).length > 0 && (
                    <div role="alert" className="bg-red-50 p-4 text-red-700">
                        {Object.values(errors).map((error, i) => (
                            <p key={i}>{String(error)}</p>
                        ))}
                    </div>
                )}
                {company && (
                    <>
                        <div className="grid gap-5 md:grid-cols-2">
                            <Form action="/admin/settings" method="put" className={panel}>
                                <h2 className={title}>{t('عُمان · ريال عُماني', 'Oman · Omani rial')} (OMR)</h2>
                                <label className={label}>
                                    {t('اسم الشركة', 'Company name')}
                                    <input
                                        name="name"
                                        required
                                        maxLength={150}
                                        defaultValue={company.name}
                                        className={fieldClass}
                                    />
                                </label>
                                <label className={label}>
                                    {t('الرقم الضريبي', 'Tax number')}
                                    <input
                                        name="tax_number"
                                        maxLength={50}
                                        defaultValue={company.tax_number ?? ''}
                                        className={fieldClass}
                                    />
                                </label>
                                <label className={label}>
                                    {t(
                                        'النسبة الموحّدة القديمة % (اتركها فارغة لضرائب البنود)',
                                        'Legacy flat rate % (leave empty for line taxes)',
                                    )}
                                    <input
                                        type="number"
                                        name="tax_rate"
                                        min="0"
                                        max="100"
                                        step="0.001"
                                        defaultValue={company.tax_rate ?? ''}
                                        className={fieldClass}
                                    />
                                </label>
                                <Link className="block underline" href="/accounting/taxes">
                                    {t('دليل ضرائب البنود', 'Line tax directory')}
                                </Link>
                                <button className={primaryButton}>{t('حفظ الإعدادات', 'Save settings')}</button>
                            </Form>
                            <section className={panel}>
                                <h2 className={title}>{t('الفروع', 'Branches')}</h2>
                                <ul className="divide-y divide-divider">
                                    {branches?.map((b) => (
                                        <li className="py-3" key={b}>
                                            {b}
                                        </li>
                                    ))}
                                </ul>
                                <Form
                                    action="/admin/settings/branches"
                                    method="post"
                                    resetOnSuccess
                                    className="space-y-4"
                                >
                                    <label className={label}>
                                        {t('اسم الفرع', 'Branch name')}
                                        <input name="name" maxLength={100} required className={fieldClass} />
                                    </label>
                                    <button className={primaryButton}>{t('إضافة فرع', 'Add branch')}</button>
                                </Form>
                            </section>
                        </div>
                        <section className={panel}>
                            <h2 className={title}>{t('الحسابات الافتراضية', 'Default accounts')}</h2>
                            <Form
                                action="/admin/settings/accounts"
                                method="post"
                                className="grid items-end gap-4 sm:grid-cols-[1fr_1fr_auto]"
                            >
                                <label className={label}>
                                    {t('الاستخدام', 'Purpose')}
                                    <select
                                        name="purpose"
                                        value={purpose}
                                        onChange={(e) => setPurpose(e.target.value)}
                                        className={fieldClass}
                                    >
                                        <option value="additional_bank">
                                            {t('إضافة بنك آخر', 'Add another bank')}
                                        </option>
                                        <option value="additional_cash">
                                            {t('إضافة صندوق آخر', 'Add another cash account')}
                                        </option>
                                        {purposes.map(([p]) => (
                                            <option key={p} value={p}>
                                                {names[p]}
                                            </option>
                                        ))}
                                    </select>
                                </label>
                                <label className={label}>
                                    {t('الحساب', 'Account')}
                                    <select
                                        key={purpose}
                                        name="account_id"
                                        required
                                        defaultValue={mappings.find(([p]) => p === purpose)?.[1] ?? ''}
                                        className={fieldClass}
                                    >
                                        <option value="">{t('اختر حسابًا', 'Select account')}</option>
                                        {accounts
                                            .filter((a) => a.kind === kind)
                                            .map((a) => (
                                                <option value={a.id} key={a.id}>
                                                    {a.code} · {a.name}
                                                </option>
                                            ))}
                                    </select>
                                </label>
                                <button className={primaryButton}>{t('ربط الحساب', 'Assign account')}</button>
                            </Form>
                            {mappings.map(([p, id]) => (
                                <p key={p}>
                                    {names[p.split(':')[0]]}: {accounts.find((a) => a.id === id)?.name}
                                </p>
                            ))}
                        </section>
                    </>
                )}
                <section className={panel}>
                    <h2 className={title}>
                        {t('إقفال الفترات المالية وإعادة فتحها', 'Close or reopen fiscal periods')}
                    </h2>
                    <p className="text-sm text-muted">
                        {t(
                            'الفترات مفتوحة افتراضيًا. إقفال السنة يمنع الترحيل في كل شهورها. إعادة فتح السنة تحافظ على إقفال الأشهر المقفلة منفردة.',
                            'Periods start open. Annual closure blocks every month. Reopening the year preserves individually closed months.',
                        )}
                    </p>
                    <Form action="/admin/settings/periods" method="post" className="grid gap-4 sm:grid-cols-3">
                        <label className={label}>
                            {t('السنة', 'Year')}
                            <input
                                type="number"
                                name="year"
                                min="1900"
                                max="9999"
                                required
                                defaultValue={new Date().getFullYear()}
                                className={fieldClass}
                            />
                        </label>
                        <label className={label}>
                            {t('الشهر', 'Month')}
                            <select className={fieldClass} name="month" defaultValue={new Date().getMonth() + 1}>
                                {Array.from({ length: 13 }, (_, m) => (
                                    <option key={m} value={m}>
                                        {periodName(m)}
                                    </option>
                                ))}
                            </select>
                        </label>
                        <label className={label}>
                            {t('الإجراء', 'Action')}
                            <select className={fieldClass} name="action">
                                <option value="close">{t('إقفال', 'Close')}</option>
                                <option value="reopen">{t('إعادة فتح', 'Reopen')}</option>
                            </select>
                        </label>
                        <label className={`${label} sm:col-span-2`}>
                            {t('سبب التغيير', 'Reason')}
                            <input name="reason" maxLength={250} required className={fieldClass} />
                        </label>
                        <button className={`${primaryButton} self-end`}>{t('تطبيق التغيير', 'Apply change')}</button>
                    </Form>
                    {periods.map(([y, m, closed, reason]) => (
                        <p className="border-t border-line pt-3 text-sm" key={`${y}-${m}`}>
                            {y} / {periodName(m)} · {closed ? t('مقفلة', 'Closed') : t('مفتوحة', 'Open')} · {reason}
                        </p>
                    ))}
                </section>
            </div>
        </PublicLayout>
    );
}
