import { Form, Head } from '@inertiajs/react';
import { useState } from 'react';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';
import PageHeader from '../components/erp/PageHeader';
import StatusBanner from '../components/StatusBanner';
import { cardClass, fieldClass } from '../components/erp/styles';
import { primaryButton } from '../components/public/buttons';

type Revision = {
    id: number;
    key: string;
    party: number | null;
    value: string | null;
    actor: number;
    reason: string;
    effective_on: string;
};
type Props = {
    parties: [number, string, string][];
    rules: [string, string[], string][];
    revisions: Revision[];
    today: string;
};
const captions: Record<string, string> = {
    sale_review: 'مراجعة أوامر البيع',
    purchase_review: 'مراجعة أوامر الشراء',
    dual: 'مراجعتان مستقلتان',
    movement_posting: 'ترحيل حركات المخزون',
    document_posting: 'ترحيل الفواتير والإشعارات',
    payroll_posting: 'ترحيل استحقاق الرواتب',
    immediate: 'فوري',
    draft: 'مسودة مرتبطة للمحاسب',
    fiscal_start: 'شهر بدء السنة المالية قبل أول قيد أو فترة',
    report_compare: 'مقارنة التقارير',
    previous: 'الفترة السابقة',
    idle_basis: 'أساس قياس الركود',
    movement: 'آخر حركة',
    sale: 'آخر بيع',
    age_step_days: 'طول فئة أعمار الديون بالأيام',
    work_schedule: 'جدول العمل',
    daily: 'يومي',
    shifts: 'ورديات',
    leave_unit: 'وحدة الإجازة',
    day: 'يوم',
    half_day: 'نصف يوم',
    hour: 'ساعة',
    workday_minutes: 'دقائق يوم العمل',
    payroll_mode: 'حساب الرواتب',
    attendance: 'الحضور',
    mixed: 'مختلط',
    payroll_hour_rate: 'أجر الساعة (ر.ع.)',
    payroll_extra_rate: 'أجر الساعة الإضافية (ر.ع.)',
    payroll_pay: 'صرف الرواتب',
    single: 'مرة واحدة',
    parts: 'دفعات',
    document_language: 'لغة فاتورة البيع',
    interface: 'لغة المستخدم',
    ar: 'العربية',
    en: 'الإنجليزية',
    bilingual: 'العربية والإنجليزية',
    allocation_order: 'اقتراح توزيع الدفعات',
    due: 'الأقدم استحقاقًا',
    issue: 'الأقدم إصدارًا',
    bank_review: 'مطابقة البنك',
    standard: 'المراجعة العادية',
    independent: 'اعتماد مستقل عن المنشئ',
    approval_basis: 'أساس حد الموافقة على الأوامر',
    conservative: 'الأكبر لكل بند',
    gross: 'قبل الخصم',
    net: 'بعد الخصم وقبل الضريبة',
    total: 'شامل الضريبة',
    month_close: 'إقفال الشهر',
    scheduled: 'تلقائي في أول يوم من الشهر التالي',
    period_mode: 'حالة الشهر عند غياب الإعداد',
    open: 'مفتوح',
    explicit: 'يتطلب فتحًا صريحًا',
    sale_numbers: 'ترقيم أوامر البيع',
    purchase_numbers: 'ترقيم أوامر الشراء',
    optional: 'يدوي أو تلقائي',
    required: 'تلقائي إلزامي',
    purchase_tax_review: 'مراجعة تعديل ضريبة المورد',
    sale_invoice_numbers: 'ترقيم فواتير البيع',
    purchase_invoice_numbers: 'ترقيم فواتير الشراء',
    sequence: 'تسلسل مستمر',
    branch_year: 'حسب الفرع والسنة',
    sale_billing: 'توقيت فوترة المبيعات',
    purchase_billing: 'توقيت فوترة المشتريات',
    delivery_parts: 'التسليم الجزئي',
    receipt_parts: 'الاستلام الجزئي',
    sale_invoice_parts: 'تجزئة فاتورة البيع',
    purchase_invoice_parts: 'تجزئة فاتورة الشراء',
    credit_basis: 'أساس حد الائتمان',
    credit_mode: 'تجاوز الائتمان',
    credit_exception: 'سقف التجاوز بموافقة مستقلة (ر.ع.)',
    supplier_variance: 'فرق سعر المورد',
    supplier_tolerance: 'حد فرق السعر حسب وحدة السماحية',
    quote_threshold: 'قيمة الشراء التي تستوجب العروض (ر.ع.)',
    minimum_quotes: 'أقل عدد لعروض الموردين',
    sale_due: 'استحقاق البيع',
    purchase_due: 'استحقاق الشراء',
    sale_tax_selection: 'اختيار ضرائب البيع',
    purchase_tax_selection: 'اختيار ضرائب الشراء',
    stock_transfer: 'التحويل المخزني',
    lot_suggestion: 'اقتراح دفعة المخزون',
    reorder_basis: 'أساس إعادة الطلب',
    expense_split: 'توزيع المصاريف الإضافية',
    delivery: 'فاتورة لكل تسليم أو استلام',
    either: 'قبل التنفيذ أو بعده',
    after_execution: 'بعد التنفيذ فقط',
    before_execution: 'الفاتورة شرط للتنفيذ',
    partial: 'السماح بجزء من الكمية',
    line: 'إكمال البند',
    order: 'إكمال الأمر',
    warn: 'تحذير',
    block: 'منع التأكيد',
    review: 'موافقة مستقلة مع سبب',
    commitments: 'الذمم والتزامات الطلبات',
    receivables: 'الذمم فقط',
    reason: 'السماح مع السبب',
    exact: 'مطابقة تامة',
    percent: 'نسبة مئوية',
    amount: 'مبلغ',
    days: 'أيام السداد',
    month_end: 'نهاية الشهر',
    flexible: 'تلقائي مع تعديل مخوّل',
    automatic: 'تلقائي فقط',
    manual: 'يدوي',
    direct: 'مباشر',
    staged: 'إرسال ثم استلام',
    expiry: 'الأقرب انتهاءً',
    oldest: 'الأقدم',
    physical: 'الفعلي',
    available: 'المتاح',
    quantity: 'حسب الكمية',
    value: 'حسب القيمة',
    weight: 'حسب الوزن',
};
const english: Record<string, string> = {
    quote_threshold: 'Minimum order value for supplier quotations (OMR)',
    minimum_quotes: 'Minimum supplier quotations',
    supplier_variance: 'Supplier price difference',
    approval_basis: 'Order approval threshold basis',
    credit_basis: 'Credit exposure basis',
    sale_due: 'Sales payment terms',
    purchase_due: 'Purchase payment terms',
    workday_minutes: 'Workday length in minutes',
    age_step_days: 'Aging interval in days',
    month_close: 'Month closing',
    scheduled: 'Automatically on the first day of the following month',
    period_mode: 'Unconfigured fiscal months',
    fiscal_start: 'First month of fiscal year',
    sale_numbers: 'Sales order numbers',
    purchase_numbers: 'Purchase order numbers',
    allocation_order: 'Payment allocation suggestion',
    expense_split: 'Landed cost distribution',
    leave_unit: 'Leave increments',
    payroll_pay: 'Salary disbursement',
    required: 'Automatic only',
    optional: 'Manual or automatic',
    open: 'Open by default',
    dual: 'Two independent approvals',
    single: 'Single step',
    parts: 'Installments',
    ar: 'Arabic',
    en: 'English',
    bilingual: 'Arabic and English',
    interface: 'Interface language',
    due: 'Oldest due first',
    issue: 'Oldest issue first',
    explicit: 'Explicit opening required',
    conservative: 'Higher amount per line',
    gross: 'Before discount',
    net: 'Discounted, excluding tax',
    total: 'Including tax',
    sale_billing: 'Sales billing timing',
    purchase_billing: 'Purchase billing timing',
    credit_exception: 'Independent credit exception cap (OMR)',
    credit_mode: 'Credit limit action',
    supplier_tolerance: 'Price tolerance in selected units',
    commitments: 'Receivables and open commitments',
    review: 'Independent approval with a reason',
    delivery: 'One invoice per delivery or receipt',
    either: 'Before or after execution',
    before_execution: 'Invoice required before execution',
    after_execution: 'Only after execution',
    partial: 'Allow partial quantity',
    line: 'Entire line',
    order: 'Entire order',
    expiry: 'Earliest expiry',
    days: 'Payment terms in days',
    reason: 'Allow with reason',
    staged: 'Dispatch then receive',
    sale_invoice_parts: 'Partial sales invoices',
    purchase_invoice_parts: 'Partial purchase invoices',
    receipt_parts: 'Partial receipts',
    delivery_parts: 'Partial delivery',
};
export default function Policies({ rules, parties, revisions, today }: Props) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const label = (key: string) =>
        key === 'annual'
            ? t('سنوي', 'Annual')
            : ar
              ? (captions[key] ?? key)
              : (english[key] ?? key.replaceAll('_', ' ').replace(/^./, (c) => c.toUpperCase()));
    const [key, select] = useState(rules[0][0]);
    const [party, setParty] = useState<number | null>(null);
    const [, choices, scope] = rules.find(([k]) => k === key)!;
    const history = revisions.filter((r) => r.key === key);
    const records = history.filter((r) => r.party === party);
    const current = (id: number | null) => history.find((r) => r.party === id && r.effective_on <= today);
    const own = current(party);
    const company = current(null);
    const base = choices[0] ?? '0';
    const effective = own?.value ?? company?.value ?? base;
    const expected = records.reduce((max, r) => Math.max(max, r.id), 0);
    const title = t('سياسات التشغيل', 'Operating policies');
    const inherit = party
        ? t('وراثة إعداد الشركة', 'Inherit company setting')
        : t('العودة للافتراضي', 'Restore default');
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <section className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader
                    title={title}
                    backHref="/admin/settings"
                    backLabel={t('إعدادات الشركة', 'Company settings')}
                    description={t(
                        'اختر السياسة والنطاق وتاريخ السريان. تتقدم الجهة على الشركة، وتبقى شروط الأوامر المعتمدة محفوظة.',
                        'Party settings take priority over company settings. Approved orders keep their terms.',
                    )}
                />
                <StatusBanner />
                <div className={cardClass + ' grid gap-5 p-5 sm:grid-cols-2 sm:p-7'}>
                    <label>
                        {t('السياسة', 'Policy')}
                        <select
                            className={fieldClass}
                            value={key}
                            onChange={(e) => {
                                select(e.target.value);
                                setParty(null);
                            }}
                        >
                            {rules.map(([k]) => (
                                <option key={k} value={k}>
                                    {label(k)}
                                </option>
                            ))}
                        </select>
                    </label>
                    <label>
                        {t('النطاق', 'Scope')}
                        <select
                            className={fieldClass}
                            disabled={!scope}
                            value={party ?? ''}
                            onChange={(e) => setParty(Number(e.target.value) || null)}
                        >
                            <option value="">{t('الشركة', 'Company')}</option>
                            {parties
                                .filter(([, , kind]) => kind === scope || kind === 'both')
                                .map(([id, name]) => (
                                    <option key={id} value={id}>
                                        {name} · #{id}
                                    </option>
                                ))}
                        </select>
                    </label>
                    <div className="rounded-lg bg-soft p-4 sm:col-span-2" aria-live="polite">
                        <p className="text-sm text-muted">
                            {t('القيمة السارية', 'Effective value')} ·{' '}
                            {own?.value != null && party
                                ? t('الجهة', 'Party')
                                : company?.value != null
                                  ? t('الشركة', 'Company')
                                  : t('الافتراضي', 'Default')}
                        </p>
                        <p className="my-2 text-xl font-semibold">{label(effective)}</p>
                        <p className="text-sm">
                            {t('الافتراضي', 'Default')} · {label(base)}{' '}
                            {party && (
                                <>
                                    {' '}
                                    / {t('الشركة', 'Company')} · {label(company?.value ?? base)}
                                </>
                            )}
                        </p>
                    </div>
                </div>
                <Form
                    key={key + ':' + party + ':' + expected}
                    disableWhileProcessing
                    action="/admin/settings/policies"
                    method="post"
                    className={cardClass + ' grid gap-5 p-5 sm:grid-cols-2 sm:p-7'}
                >
                    {({ errors, processing }) => (
                        <>
                            <input type="hidden" name="key" value={key} />
                            <input type="hidden" name="expected" value={expected} />
                            {party && <input type="hidden" name="party" value={party} />}
                            <label>
                                {t('القيمة الجديدة', 'New value')}
                                {choices.length ? (
                                    <select className={fieldClass} name="value" defaultValue={own?.value ?? ''}>
                                        <option value="">{inherit}</option>
                                        {choices.map((c) => (
                                            <option value={c} key={c}>
                                                {label(c)}
                                            </option>
                                        ))}
                                    </select>
                                ) : (
                                    <input
                                        className={fieldClass}
                                        name="value"
                                        defaultValue={own?.value ?? ''}
                                        placeholder={inherit}
                                        type="number"
                                        min="0"
                                        step={key === 'minimum_quotes' ? 1 : 0.001}
                                    />
                                )}
                            </label>
                            <label>
                                {t('يسري من', 'Effective from')}
                                <input
                                    className={fieldClass}
                                    name="effective_on"
                                    type="date"
                                    min={today}
                                    defaultValue={today}
                                    required
                                />
                            </label>
                            <label className="sm:col-span-2">
                                {t('سبب التغيير', 'Reason for change')}
                                <input className={fieldClass} name="reason" required maxLength={200} />
                            </label>
                            {Object.values(errors).map((e, i) => (
                                <p key={i} role="alert" className="text-red-700 sm:col-span-2">
                                    {String(e)}
                                </p>
                            ))}
                            <div>
                                <button className={primaryButton} disabled={processing}>
                                    {t('حفظ السياسة', 'Save policy')}
                                </button>
                            </div>
                        </>
                    )}
                </Form>
                {records.length > 0 && (
                    <section className={cardClass + ' space-y-3 p-5 sm:p-7'}>
                        <h2 className="text-lg font-semibold">{t('سجل السريان', 'Effective dates')}</h2>
                        {records.map((r) => (
                            <p key={r.id} className="flex flex-wrap justify-between gap-2 border-t border-divider pt-3">
                                <bdi>{r.effective_on}</bdi> {r.effective_on > today && t('مجدول', 'Scheduled')}
                                <strong>{r.value === null ? inherit : label(r.value)}</strong>
                                <span className="basis-full text-sm wrap-anywhere text-muted">
                                    #{r.actor} · {r.reason}
                                </span>
                            </p>
                        ))}
                    </section>
                )}
            </section>
        </PublicLayout>
    );
}
