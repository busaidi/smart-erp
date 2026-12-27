import PageHeader from '../components/erp/PageHeader';
import { Head, Link, Form, usePage } from '@inertiajs/react';
import { useState } from 'react';
import PublicLayout from '../layouts/PublicLayout';
import { usePermission } from '../components/erp/AccessLink';
import { TaxPicker, live, type Tax } from '../components/erp/TaxPicker';
import { useLocale } from '../i18n';
import { cardClass, fieldClass } from '../components/erp/styles';
import { primaryButton, secondaryButton } from '../components/public/buttons';

type Rollout = { require_approval: boolean; stage: string; sale: string[]; purchase: string[] };
type Props = {
    approvals: {
        id: number;
        tax_id: number;
        starts: string;
        ends: string | null;
        scope: string;
        reference: string;
        approved_by: number;
    }[];
    accounts: [number, string, string, string][];
    distributions: [number, number, string][];
    rollout: Rollout;
    templates: { id: number; starts: string; reference: string; boxes: string[] }[];
    missing: [number, string, boolean, boolean][];
    taxes: Tax[];
    enabled: boolean;
    legacy: string | null;
    today: string;
    parties: [number, string][];
    maps: [number, number, number, string][];
};
const url = '/accounting/taxes';
export default function Taxes({
    taxes,
    enabled,
    legacy,
    today,
    parties,
    maps,
    missing,
    rollout,
    templates,
    accounts,
    distributions,
    approvals,
}: Props) {
    const editItem = usePermission('inventory.update');
    const ar = useLocale() === 'ar',
        t = (a: string, b: string) => (ar ? a : b);
    const title = t('دليل الضرائب', 'Tax directory'),
        manage = usePermission('accounting.taxes');
    const finance = usePermission('accounting.close_vat') && manage;
    const { errors } = usePage().props;
    const [next, setNext] = useState(rollout);
    const stages: Record<string, string> = {
        drafts: t('المسودات فقط', 'Drafts only'),
        single: t('بند واحد لكل فاتورة', 'One line per invoice'),
        grouped: t('فواتير متعددة البنود', 'Multi-line invoices'),
    };
    const [taxId, setTaxId] = useState(0);
    const [splits, setSplits] = useState<{ account: number; share: string }[]>([]);
    const selectedTax = taxes.find((t) => t.id === taxId);
    const initial: Tax = {
        id: 0,
        code: '',
        ar: '',
        en: '',
        label: '',
        side: 'sale',
        category: 'standard',
        scope: 'goods',
        method: 'percent',
        amount: '5',
        included: false,
        compound: false,
        preferred: false,
        active: true,
        starts: today,
        ends: null,
        children: [],
        position: 10,
        bucket: 'VAT',
        box_id: '1a',
        refund_box: '1a',
        recover: '100',
    };
    const [v, set] = useState(initial),
        [filter, search] = useState(''),
        [side, select] = useState(''),
        [state, status] = useState('');
    const update = (change: Partial<Tax>) => set({ ...v, ...change });
    const sideNames: Record<string, string> = {
        sale: t('مبيعات', 'Sales'),
        purchase: t('مشتريات', 'Purchases'),
        internal: t('مكوّن مجموعة', 'Group member'),
    };
    const cats: Record<string, string> = {
        standard: t('أساسية', 'Standard'),
        zero: t('صفرية', 'Zero-rated'),
        exempt: t('معفاة', 'Exempt'),
        outside: t('خارج النطاق', 'Outside scope'),
        extra: t('إضافية', 'Additional'),
        group: t('مجموعة', 'Group'),
        ...(v.side === 'purchase'
            ? { reverse: t('احتساب عكسي', 'Reverse charge'), import: t('استيراد', 'Import') }
            : {}),
    };
    const field = (key: keyof Tax, text: string, type = 'text', max = 100) => (
        <label>
            {text}
            <input
                className={fieldClass}
                name={key}
                required={key !== 'ends'}
                value={String(v[key] ?? '')}
                type={type}
                step={key === 'position' ? 1 : type === 'number' ? '0.001' : undefined}
                min={type === 'number' ? 0 : undefined}
                maxLength={max}
                onChange={(e) =>
                    update({ [key]: key === 'position' ? Number(e.target.value) : e.target.value || null })
                }
            />
        </label>
    );
    const list = (values: Record<string, string>) =>
        Object.entries(values).map(([k, text]) => (
            <option key={k} value={k}>
                {text}
            </option>
        ));
    const reason = (
        <input className={fieldClass} name="reason" required placeholder={t('سبب التغيير', 'Reason for change')} />
    );
    const choices = taxes
        .filter((x) => x.active && x.side !== 'internal')
        .map((x) => (
            <option key={x.id} value={x.id}>
                {x.code} · {sideNames[x.side]}
            </option>
        ));
    const name = (id: number) => taxes.find((x) => x.id === id)?.code;
    const panel = `${cardClass} space-y-4 p-5`;
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <section className="page-container space-y-5 py-7 sm:py-10 text-sm">
                <PageHeader
                    backHref="/accounting"
                    backLabel={t('المحاسبة', 'Accounting')}
                    title={title}
                    action={
                        <Link className={secondaryButton} href="/accounting/vat">
                            {t('مركز ضريبة القيمة المضافة', 'VAT centre')}
                        </Link>
                    }
                />
                {Object.values(errors).map((e, i) => (
                    <p key={i} role="alert" className="text-red-700">
                        {String(e)}
                    </p>
                ))}
                <section className={panel}>
                    <h2 className="font-bold">
                        {enabled
                            ? t('ضرائب البنود مفعلة', 'Line taxes enabled')
                            : legacy != null
                              ? `${t('النسبة الموحّدة', 'Flat rate')} ${legacy}%`
                              : t('الضريبة معطّلة', 'Taxes disabled')}
                    </h2>
                    <p>
                        {t(
                            'عرّف الضرائب ثم اربطها بالمواد. لا تفعّل الاحتساب قبل اعتماد المالية ومراجعة المواد.',
                            'Define taxes and assign them to items. Enable only after finance approval and item review.',
                        )}
                    </p>
                    {missing.length > 0 && (
                        <details>
                            <summary className="cursor-pointer text-amber-800">
                                {t('مواد تحتاج مراجعة الضرائب', 'Items missing tax defaults')} · {missing.length}
                            </summary>
                            {missing.map(([id, name, sale, purchase]) => (
                                <p className="my-2" key={id}>
                                    {editItem ? (
                                        <Link className="underline" href={`/inventory/${id}/edit`}>
                                            {name}
                                        </Link>
                                    ) : (
                                        name
                                    )}{' '}
                                    ·{' '}
                                    {[sale && t('بيع', 'Sales'), purchase && t('شراء', 'Purchases')]
                                        .filter(Boolean)
                                        .join(' / ')}
                                </p>
                            ))}
                        </details>
                    )}
                    {finance && (
                        <details>
                            <summary className="cursor-pointer underline">
                                {t('تغيير وضع الاحتساب', 'Change calculation mode')}
                            </summary>
                            <Form action={`${url}/options`} method="post" className="mt-3 flex flex-wrap gap-3">
                                <input type="hidden" name="action" value={enabled ? 'disable' : 'enable'} />
                                <label>
                                    {t('السبب ومرجع قرار المالية', 'Reason and finance decision reference')}
                                    {reason}
                                </label>
                                <button className={secondaryButton}>
                                    {enabled ? t('تعطيل', 'Disable') : t('تفعيل ضرائب البنود', 'Enable line taxes')}
                                </button>
                            </Form>
                        </details>
                    )}
                </section>
                {finance && (
                    <details className={panel}>
                        <summary className="cursor-pointer text-lg font-semibold">
                            {t('إصدار الفواتير', 'Invoice rollout')} · {stages[rollout.stage]}
                        </summary>
                        <p>
                            {t(
                                'يتحكم هذا الخيار في الفواتير الجديدة فقط. تبقى المسودات والقراءة والطباعة والإشعارات متاحة حسب صلاحيات المستخدم.',
                                'This controls new invoices only. Drafts, viewing, printing and credit notes remain available according to permissions.',
                            )}
                        </p>
                        <Form
                            disableWhileProcessing
                            method="post"
                            action={url + '/options'}
                            className="space-y-4"
                            key={JSON.stringify(rollout)}
                            transform={(data) => ({
                                action: 'rollout',
                                reason: data.reason,
                                settings: JSON.stringify(next),
                            })}
                        >
                            <label className="block">
                                {t('مرحلة الإصدار', 'Issuing stage')}
                                <select
                                    className={fieldClass}
                                    value={next.stage}
                                    onChange={(ev) => setNext({ ...next, stage: ev.target.value })}
                                >
                                    {list(stages)}
                                </select>
                            </label>
                            <label className="flex items-center gap-2">
                                <input
                                    type="checkbox"
                                    checked={next.require_approval}
                                    onChange={(event) => setNext({ ...next, require_approval: event.target.checked })}
                                />
                                {t(
                                    'اشترط ضرائب البنود واعتمادًا ماليًا ساريًا لكل رمز قبل الإصدار',
                                    'Require line taxes and current finance approval per code before issuing',
                                )}
                            </label>
                            <div className="grid gap-4 sm:grid-cols-2">
                                {(['sale', 'purchase'] as const).map((direction) => (
                                    <fieldset key={direction} className="space-y-2">
                                        <legend className="font-semibold">{sideNames[direction]}</legend>
                                        {['standard', 'zero', 'exempt', 'outside', 'extra'].map((category) => (
                                            <label key={category} className="flex items-center gap-2">
                                                <input
                                                    type="checkbox"
                                                    checked={next[direction].includes(category)}
                                                    onChange={(ev) =>
                                                        setNext({
                                                            ...next,
                                                            [direction]: ev.target.checked
                                                                ? [...next[direction], category]
                                                                : next[direction].filter((v) => v !== category),
                                                        })
                                                    }
                                                />
                                                {cats[category]}
                                            </label>
                                        ))}
                                    </fieldset>
                                ))}
                            </div>
                            <p className="text-muted">
                                {t(
                                    'تسري التصنيفات عند تفعيل ضرائب البنود. إصدار فواتير الاستيراد والاحتساب العكسي غير متاح لحين اعتماد المعالجة.',
                                    'Categories apply when line taxes are enabled. Import and reverse charge invoices are unavailable pending approval of their treatment.',
                                )}
                            </p>
                            <label className="block">
                                {t(
                                    'سبب التغيير ومرجع موافقة المالية عند التفعيل',
                                    'Reason and finance approval reference when enabling',
                                )}
                                {reason}
                            </label>
                            <button className={primaryButton}>{t('حفظ ضوابط الإصدار', 'Save issuing controls')}</button>
                        </Form>
                    </details>
                )}
                {finance && (
                    <details className={panel}>
                        <summary className="cursor-pointer text-lg font-semibold">
                            {t('نماذج الإقرار الضريبي', 'VAT return templates')}
                        </summary>
                        <p>
                            {t(
                                'أدخل مرجع النموذج الذي اعتمدته المالية وخاناته بالترتيب. يسري كل نموذج حتى بداية النموذج التالي. لا يمكن تغيير فترة قيد المراجعة أو مغلقة.',
                                'Enter the version approved by finance and its boxes in order. Each version applies until the next one starts. Periods under review and closed periods are protected.',
                            )}
                        </p>
                        {templates.map((template) => (
                            <p key={template.id} className="wrap-anywhere">
                                <bdi>{template.starts}</bdi> · {template.reference} ·{' '}
                                <bdi dir="ltr">{template.boxes.join(', ')}</bdi>
                            </p>
                        ))}
                        <Form
                            disableWhileProcessing
                            resetOnSuccess
                            method="post"
                            action={url + '/options'}
                            className="grid gap-4 sm:grid-cols-2"
                            transform={(data) => ({
                                action: 'template',
                                reason: data.reason,
                                settings: JSON.stringify({
                                    reference: data.template_reference,
                                    starts: data.template_starts,
                                    boxes: String(data.template_boxes)
                                        .split(/[,،\n]/)
                                        .map((b) => b.trim())
                                        .filter(Boolean),
                                }),
                            })}
                        >
                            <label>
                                {t('مرجع النموذج المعتمد', 'Approved template reference')}
                                <input required name="template_reference" maxLength={150} className={fieldClass} />
                            </label>
                            <label>
                                {t('يسري من', 'Effective from')}
                                <input required type="date" name="template_starts" className={fieldClass} />
                            </label>
                            <label>
                                {t('رموز الخانات مفصولة بفاصلة', 'Comma-separated box identifiers')}
                                <input required name="template_boxes" dir="ltr" className={fieldClass} />
                            </label>
                            <label>
                                {t('مرجع اعتماد المالية', 'Finance approval reference')}
                                {reason}
                            </label>
                            <button className={primaryButton}>{t('إضافة نموذج', 'Add template')}</button>
                        </Form>
                    </details>
                )}
                {finance && (
                    <details className={panel}>
                        <summary className="cursor-pointer text-lg font-semibold">
                            {t('توزيع الضريبة على الحسابات', 'VAT account allocation')}
                        </summary>
                        <p className="text-muted">
                            {t(
                                'توزَّع ضريبة المبيعات والمدخلات القابلة للخصم حسب الرمز. استخدم حسابات مخصّصة للضريبة فقط. حذف كل الصفوف يعيد حساب الشركة الافتراضي للفواتير الجديدة.',
                                'Allocate output VAT and deductible input VAT by code. Use dedicated VAT accounts. Removing all shares restores the company default for future invoices.',
                            )}
                        </p>
                        <Form
                            method="post"
                            action={url + '/options'}
                            disableWhileProcessing
                            className="space-y-3"
                            transform={(data) => ({
                                action: 'distribution',
                                id: taxId,
                                settings: JSON.stringify(splits),
                                reason: data.reason,
                            })}
                        >
                            <label className="block">
                                {t('الرمز الضريبي', 'Tax code')}
                                <select
                                    className={fieldClass}
                                    required
                                    value={taxId || ''}
                                    onChange={(event) => {
                                        const id = Number(event.target.value);
                                        setTaxId(id);
                                        setSplits(
                                            distributions
                                                .filter(([tax]) => tax === id)
                                                .map(([, account, share]) => ({ account, share })),
                                        );
                                    }}
                                >
                                    <option value="">{t('اختر', 'Select')}</option>
                                    {taxes
                                        .filter(
                                            (t) =>
                                                t.active &&
                                                t.side !== 'internal' &&
                                                ['standard', 'extra'].includes(t.category),
                                        )
                                        .map((t) => (
                                            <option key={t.id} value={t.id}>
                                                {t.code} · {sideNames[t.side]} · {t.starts}
                                            </option>
                                        ))}
                                </select>
                            </label>
                            {selectedTax && (
                                <>
                                    <p>
                                        {t('خانة الفاتورة والإشعار ونسبة الخصم', 'Invoice box, note box and recovery')} ·{' '}
                                        {selectedTax.box_id} · {selectedTax.refund_box} · {selectedTax.recover}%
                                    </p>
                                    {splits.map((part, index) => (
                                        <div className="grid items-end gap-3 sm:grid-cols-3" key={index}>
                                            <label>
                                                {t('الحساب', 'Account')}
                                                <select
                                                    required
                                                    className={fieldClass}
                                                    value={part.account || ''}
                                                    onChange={(ev) =>
                                                        setSplits(
                                                            splits.map((p, i) =>
                                                                i === index
                                                                    ? { ...p, account: Number(ev.target.value) }
                                                                    : p,
                                                            ),
                                                        )
                                                    }
                                                >
                                                    <option value="">{t('اختر', 'Select')}</option>
                                                    {accounts
                                                        .filter(
                                                            (a) =>
                                                                a[3] ===
                                                                (selectedTax.side === 'sale' ? 'liability' : 'asset'),
                                                        )
                                                        .map(([id, code, name]) => (
                                                            <option key={id} value={id}>
                                                                {code} · {name}
                                                            </option>
                                                        ))}
                                                </select>
                                            </label>
                                            <label>
                                                {t('النسبة %', 'Share %')}
                                                <input
                                                    type="number"
                                                    min=".001"
                                                    step=".001"
                                                    max="100"
                                                    required
                                                    className={fieldClass}
                                                    value={part.share}
                                                    onChange={(ev) =>
                                                        setSplits(
                                                            splits.map((p, i) =>
                                                                i === index ? { ...p, share: ev.target.value } : p,
                                                            ),
                                                        )
                                                    }
                                                />
                                            </label>
                                            <button
                                                type="button"
                                                className={secondaryButton}
                                                onClick={() => setSplits(splits.filter((_, i) => i !== index))}
                                            >
                                                {t('حذف', 'Remove')}
                                            </button>
                                        </div>
                                    ))}
                                    <button
                                        type="button"
                                        className={secondaryButton}
                                        disabled={splits.length >= 20}
                                        onClick={() =>
                                            setSplits([...splits, { account: 0, share: splits.length ? '' : '100' }])
                                        }
                                    >
                                        {t('إضافة حساب', 'Add account')}
                                    </button>
                                    <label className="block">
                                        {t('مرجع اعتماد المالية', 'Finance approval reference')}
                                        {reason}
                                    </label>
                                    <button className={primaryButton}>
                                        {t('حفظ التوزيع', 'Save account allocation')}
                                    </button>
                                </>
                            )}
                        </Form>
                    </details>
                )}
                {finance && (
                    <details className={panel}>
                        <summary className="cursor-pointer text-lg font-semibold">
                            {t('اعتمادات الرموز الضريبية', 'Tax code approvals')}
                        </summary>
                        <p className="text-muted">
                            {t(
                                'سجّل فقط القرارات المعتمدة من المالية. عند اشتراط الموافقة يجب أن يغطي الاعتماد تاريخ الضريبة لكل مكوّن، بما فيه مكوّنات المجموعات. إلغاء الاعتماد يوقف استعماله في الفواتير الجديدة.',
                                'Record only decisions approved by finance. When required, approval must cover each tax component on the tax date, including group members. Revocation prevents use on new invoices.',
                            )}
                        </p>
                        {approvals.map((a) => (
                            <div key={a.id} className="space-y-2 border-t border-line pt-3 wrap-anywhere">
                                <p>
                                    <bdi>{name(a.tax_id)}</bdi> ·{' '}
                                    <bdi>
                                        {a.starts} – {a.ends ?? '…'}
                                    </bdi>{' '}
                                    · {a.reference} · {a.scope} · {t('المعتمد', 'Approved by')} #{a.approved_by}
                                </p>
                                <Form
                                    disableWhileProcessing
                                    action={url + '/options'}
                                    method="post"
                                    className="flex flex-wrap items-end gap-3"
                                >
                                    <input name="action" type="hidden" value="revoke" />
                                    <input name="id" type="hidden" value={a.id} />
                                    <label>
                                        {t('سبب سحب الاعتماد', 'Reason for revocation')}
                                        {reason}
                                    </label>
                                    <button className={secondaryButton}>{t('سحب الاعتماد', 'Revoke approval')}</button>
                                </Form>
                            </div>
                        ))}
                        <Form
                            disableWhileProcessing
                            resetOnSuccess
                            action={url + '/options'}
                            method="post"
                            className="grid gap-4 sm:grid-cols-2"
                            transform={(data) => ({
                                action: 'approve',
                                id: data.tax,
                                reason: data.reason,
                                settings: JSON.stringify({
                                    starts: data.valid_from,
                                    ends: data.valid_until || null,
                                    reference: data.reference,
                                }),
                            })}
                        >
                            <label>
                                {t('الرمز', 'Tax code')}
                                <select name="tax" required className={fieldClass} defaultValue="">
                                    <option value="">{t('اختر', 'Select')}</option>
                                    {taxes
                                        .filter((x) => x.active && !['import', 'reverse', 'group'].includes(x.category))
                                        .map((x) => (
                                            <option key={x.id} value={x.id}>
                                                {x.code} · {sideNames[x.side]} · {x.starts}
                                            </option>
                                        ))}
                                </select>
                            </label>
                            <label>
                                {t('مرجع الموافقة', 'Approval reference')}
                                <input name="reference" required maxLength={150} className={fieldClass} />
                            </label>
                            <label>
                                {t('بداية السريان', 'Effective from')}
                                <input name="valid_from" type="date" required className={fieldClass} />
                            </label>
                            <label>
                                {t('نهاية السريان إن وجدت', 'Expiry if applicable')}
                                <input name="valid_until" type="date" className={fieldClass} />
                            </label>
                            <label>
                                {t('نطاق التطبيق', 'Applicable scope')}
                                <input name="reason" required maxLength={250} className={fieldClass} />
                            </label>
                            <button className={primaryButton}>{t('تسجيل الاعتماد', 'Record approval')}</button>
                        </Form>
                    </details>
                )}
                {manage && (
                    <details className={panel} key={taxes.length}>
                        <summary className="cursor-pointer text-lg font-semibold">
                            {t('＋ تعريف ضريبة أو إصدار جديد', '＋ New tax or version')}
                        </summary>
                        <Form
                            action={url}
                            method="post"
                            transform={() => ({ data: JSON.stringify(v) })}
                            onSuccess={() => set(initial)}
                            className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3"
                        >
                            {field('code', t('الرمز', 'Code'), 'text', 40)}
                            {field('ar', t('الاسم العربي', 'Arabic name'))}
                            {field('en', t('الاسم الإنجليزي', 'English name'))}
                            <label>
                                {t('الاستخدام', 'Use')}
                                <select
                                    name="side"
                                    className={fieldClass}
                                    value={v.side}
                                    onChange={(e) => {
                                        const side = e.target.value,
                                            box = side === 'purchase' ? '6a' : '1a';
                                        update({
                                            side,
                                            box_id: box,
                                            refund_box: box,
                                            children: [],
                                            category: 'standard',
                                            method: 'percent',
                                            amount: '5',
                                        });
                                    }}
                                >
                                    {list(sideNames)}
                                </select>
                            </label>
                            <label>
                                {t('التصنيف', 'Category')}
                                <select
                                    className={fieldClass}
                                    name="category"
                                    value={v.category}
                                    onChange={(e) => {
                                        const category = e.target.value;
                                        update({
                                            category,
                                            method: category === 'group' ? 'group' : 'percent',
                                            children: [],
                                            amount: ['standard', 'extra', 'reverse', 'import'].includes(category)
                                                ? '5'
                                                : '0',
                                            included: false,
                                            compound: false,
                                            box_id:
                                                category === 'standard' ? (v.side === 'purchase' ? '6a' : '1a') : '',
                                            refund_box:
                                                category === 'standard' ? (v.side === 'purchase' ? '6a' : '1a') : '',
                                        });
                                    }}
                                >
                                    {list(cats)}
                                </select>
                            </label>
                            <label>
                                {t('النطاق', 'Scope')}
                                <select
                                    className={fieldClass}
                                    value={v.scope}
                                    onChange={(e) => update({ scope: e.target.value })}
                                >
                                    {list({
                                        goods: t('سلع', 'Goods'),
                                        services: t('خدمات', 'Services'),
                                        both: t('كلاهما', 'Both'),
                                    })}
                                </select>
                            </label>
                            {v.category === 'extra' && (
                                <label>
                                    {t('الحساب', 'Calculation')}
                                    <select
                                        className={fieldClass}
                                        value={v.method}
                                        onChange={(e) => update({ method: e.target.value })}
                                    >
                                        {list({ percent: '%', fixed: t('مبلغ لكل وحدة', 'Fixed per unit') })}
                                    </select>
                                </label>
                            )}
                            {['standard', 'extra', 'reverse', 'import'].includes(v.category) &&
                                field('amount', v.method === 'percent' ? t('النسبة %', 'Rate %') : 'OMR', 'number')}
                            {v.method === 'group' ? (
                                <TaxPicker
                                    title={t('مكوّنات المجموعة', 'Group members')}
                                    taxes={taxes.filter(
                                        (x) =>
                                            x.active &&
                                            x.method !== 'group' &&
                                            (x.side === v.side || x.side === 'internal'),
                                    )}
                                    ids={v.children}
                                    change={(children) => update({ children })}
                                />
                            ) : (
                                field('position', t('ترتيب الحساب', 'Calculation order'), 'number')
                            )}
                            {field('label', t('تسمية الفاتورة', 'Invoice label'))}
                            {field('bucket', t('مجموعة العرض', 'Display group'), 'text', 60)}
                            {field('starts', t('بداية السريان', 'Effective from'), 'date')}
                            {field('ends', t('النهاية (اختياري)', 'End (optional)'), 'date')}
                            {field('box_id', t('خانة الإقرار', 'Return box'), 'text', 30)}
                            {field('refund_box', t('خانة الإشعارات', 'Refund box'), 'text', 30)}
                            {v.side !== 'sale' &&
                                field('recover', t('نسبة الخصم المسموح %', 'Recoverable %'), 'number')}
                            {(['included', 'compound', 'preferred'] as const).map((key, i) => (
                                <label key={key} className="flex items-center gap-2">
                                    <input
                                        type="checkbox"
                                        disabled={
                                            key !== 'preferred' && ['group', 'reverse', 'import'].includes(v.category)
                                        }
                                        checked={v[key]}
                                        onChange={(e) => update({ [key]: e.target.checked })}
                                    />
                                    {
                                        [
                                            t('السعر شامل', 'Included in price'),
                                            t('تضاف لأساس الضريبة التالية', 'Affects next base'),
                                            t('افتراضية للمواد الجديدة', 'Default for new items'),
                                        ][i]
                                    }
                                </label>
                            ))}
                            <p className="sm:col-span-2">
                                {t(
                                    'راجع خانات الإقرار قبل الحفظ. الحسابات حسب ربط المدخلات والمخرجات في إعدادات الشركة.',
                                    'Verify return boxes. Posting uses company input and output tax accounts.',
                                )}
                            </p>
                            <button className={primaryButton}>{t('حفظ التعريف', 'Save tax')}</button>
                        </Form>
                    </details>
                )}
                <section className={panel}>
                    <div className="grid gap-3 sm:grid-cols-3">
                        <input
                            type="search"
                            className={fieldClass}
                            placeholder={t('الاسم أو الرمز', 'Name or code')}
                            value={filter}
                            onChange={(e) => search(e.target.value)}
                        />
                        <select
                            className={fieldClass}
                            aria-label={t('الاستخدام', 'Use')}
                            value={side}
                            onChange={(e) => select(e.target.value)}
                        >
                            {list({ '': t('كل الاستخدامات', 'All uses'), ...sideNames })}
                        </select>
                        <select
                            className={fieldClass}
                            aria-label={t('الحالة', 'State')}
                            value={state}
                            onChange={(e) => status(e.target.value)}
                        >
                            {list({
                                '': t('كل الحالات', 'All states'),
                                live: t('سارية', 'Effective'),
                                inactive: t('غير سارية', 'Not effective'),
                            })}
                        </select>
                    </div>
                    {!taxes.length && <p>{t('لا توجد ضرائب معرّفة بعد.', 'No taxes have been defined.')}</p>}
                    {taxes
                        .filter(
                            (x) =>
                                (!side || x.side === side) &&
                                (!state || live(x, today) === (state === 'live')) &&
                                `${x.ar} ${x.en} ${x.code}`.toLowerCase().includes(filter.toLowerCase()),
                        )
                        .map((x) => (
                            <details key={x.id} className="border-t border-line pt-3 wrap-anywhere">
                                <summary className="cursor-pointer font-semibold">
                                    {x.code} · {ar ? x.ar : x.en} · {sideNames[x.side]} ·{' '}
                                    {x.method === 'group'
                                        ? x.children.map(name).join(', ')
                                        : `${x.amount}${x.method === 'fixed' ? ' OMR' : '%'}`}{' '}
                                    · {live(x, today) ? t('سارية', 'Effective') : t('غير سارية', 'Not effective')}
                                </summary>
                                <p className="my-3">
                                    {x.starts} — {x.ends ?? '…'} · {x.bucket} · {x.label} ·{' '}
                                    {t('الإقرار / الإشعار', 'Return / note')}: {x.box_id} / {x.refund_box} ·{' '}
                                    {x.included ? t('شامل', 'Included') : t('غير شامل', 'Excluded')}
                                </p>
                                {manage && x.active && (
                                    <Form
                                        action={`${url}/options`}
                                        method="post"
                                        className="grid items-end gap-3 sm:grid-cols-3"
                                    >
                                        <input type="hidden" name="id" value={x.id} />
                                        {reason}
                                        <label>
                                            {t('آخر يوم للسريان', 'Last effective day')}
                                            <input name="ends" type="date" className={fieldClass} />
                                        </label>
                                        <div className="flex flex-wrap gap-3">
                                            <button className="underline" name="action" value="end">
                                                {t('تحديد النهاية', 'Set end date')}
                                            </button>
                                            <button name="action" value="archive" className="text-red-700">
                                                {t('أرشفة', 'Archive')}
                                            </button>
                                        </div>
                                    </Form>
                                )}
                            </details>
                        ))}
                </section>
                {manage && (
                    <details className={panel}>
                        <summary className="cursor-pointer font-bold">
                            {t('الوضع الضريبي حسب الجهة', 'Tax mapping by party')}
                        </summary>
                        <Form action={`${url}/options`} method="post" className="grid gap-3 sm:grid-cols-3">
                            <input type="hidden" name="action" value="map" />
                            <label>
                                {t('الجهة', 'Party')}
                                <select required name="party" className={fieldClass}>
                                    {parties.map(([id, n]) => (
                                        <option key={id} value={id}>
                                            {n}
                                        </option>
                                    ))}
                                </select>
                            </label>
                            <label>
                                {t('الأصل', 'Original')}
                                <select required name="id" className={fieldClass}>
                                    {choices}
                                </select>
                            </label>
                            <label>
                                {t('البديل', 'Replacement')}
                                <select required name="replacement" className={fieldClass}>
                                    {choices}
                                </select>
                            </label>
                            {reason}
                            <button className={primaryButton}>{t('حفظ الاستبدال', 'Save mapping')}</button>
                        </Form>
                        {maps.map(([party, id, target, why]) => (
                            <Form
                                key={`${party}:${id}`}
                                method="post"
                                action={`${url}/options`}
                                className="flex flex-wrap gap-3"
                            >
                                <input type="hidden" name="action" value="remove" />
                                <input type="hidden" name="id" value={id} />
                                <input type="hidden" name="party" value={party} />
                                {parties.find(([k]) => k === party)?.[1]} · {name(id)} → {name(target)} · {why}
                                {reason}
                                <button className="underline">{t('حذف', 'Remove')}</button>
                            </Form>
                        ))}
                    </details>
                )}
            </section>
        </PublicLayout>
    );
}
