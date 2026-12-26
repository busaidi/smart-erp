import PageHeader from '../../../components/erp/PageHeader';
import { Form, Head, Link, usePage } from '@inertiajs/react';
import { useState } from 'react';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { usePermission } from '../../../components/erp/AccessLink';
import { cardClass, fieldClass } from '../../../components/erp/styles';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';

type Voucher = {
    id: number;
    reference: string;
    kind: 'receipt' | 'payment' | 'expense' | 'transfer';
    entity_id: number | null;
    fund: string;
    destination: string | null;
    payroll: boolean;
    amount: number;
    available: number;
    entry_date: string;
    description: string;
    reversed_by: number | null;
    reason: string | null;
};
type Props = {
    today: string;
    enabled: boolean;
    parties: [number, string][];
    balances: [number, boolean, string][];
    invoices: [number, number, boolean, string, string, string, number][];
    vouchers: Voucher[];
    allocations: [number, number, string][];
    sources: [string, number, number][];
    funds: [string, string, string][];
    matches: [number, string, string][];
    checks: [string, string, string][];
};
const url = '/accounting/treasury';
const panel = `${cardClass} space-y-4 p-6`;
const form = 'grid items-end gap-4 sm:grid-cols-2 lg:grid-cols-3';
export default function Treasury({
    today,
    enabled,
    parties,
    balances,
    invoices,
    vouchers,
    allocations,
    sources,
    funds,
    matches,
    checks,
}: Props) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const approve = usePermission('accounting.approve') && enabled;
    const { errors } = usePage().props;
    const [party, setParty] = useState(0);
    const [kind, setKind] = useState('receipt');
    const name = (id: number) => parties.find(([key]) => key === id)?.[1];
    const options = parties.map(([id, label]) => (
        <option key={id} value={id}>
            #{id} · {label}
        </option>
    ));
    const labels = {
        receipt: t('قبض', 'Receipt'),
        payment: t('صرف لمورد', 'Supplier payment'),
        expense: t('مصروف', 'Expense'),
        transfer: t('تحويل إلى الحساب الآخر', 'Transfer to other fund'),
    };
    const fund = (key: string) => funds.find(([k]) => k === key)?.[2] ?? key;
    const side = (sale: boolean) => (sale ? t('عملاء', 'Customers') : t('موردون', 'Suppliers'));
    const title = t('الذمم والخزينة', 'Balances and treasury');
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <div className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader backHref="/accounting" backLabel={t('المحاسبة', 'Accounting')} title={`${title} · OMR`} />
                {!enabled && (
                    <p role="status" className="border-s-2 border-amber-600 ps-4">
                        {t(
                            'بانتظار مراجعة المالية. تعرض الشاشة بيانات الفوترة فقط، ولا تُنشئ قيودًا أو سندات.',
                            'Pending finance review. Billing data only; posting and vouchers are disabled.',
                        )}
                    </p>
                )}
                {Object.entries(errors).map(([key, value]) => (
                    <p role="alert" className="text-red-700" key={key}>
                        {String(value)}
                    </p>
                ))}
                <div className={panel}>
                    <h2 className="text-lg font-semibold">
                        {t('كشف الجهة وأعمار الديون', 'Party statement and aging')} · {today}
                    </h2>
                    <select
                        className={fieldClass}
                        aria-label={t('الجهة', 'Party')}
                        value={party}
                        onChange={(e) => setParty(Number(e.target.value))}
                    >
                        <option value={0}>{t('كل الجهات', 'All parties')}</option>
                        {options}
                    </select>
                    {balances
                        .filter(([id]) => !party || party === id)
                        .map(([id, sale, total]) => (
                            <p key={`${id}:${sale}`} className="font-semibold">
                                {name(id)} · {side(sale)} · {total}
                            </p>
                        ))}
                    <div className="overflow-x-auto">
                        <table className="w-full whitespace-nowrap text-start text-sm">
                            <thead>
                                <tr>
                                    {[
                                        t('فاتورة', 'Invoice'),
                                        t('الجهة', 'Party'),
                                        t('الاستحقاق', 'Due'),
                                        t('الإجمالي', 'Total'),
                                        t('المتبقي', 'Open'),
                                        t('أيام التأخير', 'Days overdue'),
                                    ].map((h) => (
                                        <th key={h} className="p-3 text-start">
                                            {h}
                                        </th>
                                    ))}
                                </tr>
                            </thead>
                            <tbody>
                                {invoices
                                    .filter(([, id]) => !party || party === id)
                                    .map(([doc, id, sale, due, total, open, days]) => (
                                        <tr key={doc} className="border-t border-divider">
                                            {[
                                                `#${doc}`,
                                                `${name(id)} · ${side(sale)}`,
                                                due,
                                                total,
                                                open,
                                                Number(open) > 0 ? Math.max(days, 0) : 0,
                                            ].map((v, i) => (
                                                <td key={i} className="p-3">
                                                    {v}
                                                </td>
                                            ))}
                                        </tr>
                                    ))}
                            </tbody>
                        </table>
                    </div>
                    {!invoices.length && <p>{t('لا توجد فواتير بعد.', 'No invoices yet.')}</p>}
                    {checks.map(([key, subledger, ledger]) => (
                        <p key={key}>
                            {key === 'inventory' ? t('المخزون', 'Inventory') : side(key === 'receivable')} ·{' '}
                            {t('الرصيد التفصيلي', 'Subledger')} {subledger} · {t('الأستاذ', 'Ledger')} {ledger}
                        </p>
                    ))}
                    {funds.map(([key, value]) => (
                        <p key={key}>
                            {fund(key)} · {value}
                        </p>
                    ))}
                </div>
                {approve && (
                    <Form method="post" action={url} className={`${panel} ${form}`}>
                        <label>
                            {t('نوع السند', 'Voucher type')}
                            <select
                                name="kind"
                                className={fieldClass}
                                value={kind}
                                onChange={(e) => setKind(e.target.value)}
                            >
                                {Object.entries(labels).map(([id, text]) => (
                                    <option key={id} value={id}>
                                        {text}
                                    </option>
                                ))}
                            </select>
                        </label>
                        <label>
                            {t('المرجع', 'Reference')}
                            <input required name="reference" className={fieldClass} />
                        </label>
                        {['receipt', 'payment'].includes(kind) && (
                            <label>
                                {t('الجهة', 'Party')}
                                <select required name="entity_id" className={fieldClass} defaultValue={party || ''}>
                                    <option value="" />
                                    {options}
                                </select>
                            </label>
                        )}
                        <label>
                            {t('الحساب', 'Fund')}
                            <select name="fund" className={fieldClass}>
                                {funds.map(([key]) => (
                                    <option key={key} value={key}>
                                        {fund(key)}
                                    </option>
                                ))}
                            </select>
                        </label>
                        {kind === 'transfer' && (
                            <label>
                                {t('إلى حساب', 'Destination account')}
                                <select name="destination" required className={fieldClass}>
                                    <option value="">{t('اختر حسابًا آخر', 'Select another account')}</option>
                                    {funds.map(([key, , text]) => (
                                        <option key={key} value={key}>
                                            {text}
                                        </option>
                                    ))}
                                </select>
                            </label>
                        )}
                        <label>
                            {t('التاريخ', 'Date')}
                            <input
                                required
                                type="date"
                                max={today}
                                defaultValue={today}
                                name="entry_date"
                                className={fieldClass}
                            />
                        </label>
                        <label>
                            {t('المبلغ', 'Amount')}
                            <input
                                required
                                name="amount"
                                type="number"
                                min="0.001"
                                step="0.001"
                                className={fieldClass}
                            />
                        </label>
                        <label>
                            {t('البيان', 'Description')}
                            <input required name="description" className={fieldClass} />
                        </label>
                        <button className={primaryButton}>{t('ترحيل السند', 'Post voucher')}</button>
                    </Form>
                )}
                {vouchers
                    .filter((v) => !party || v.entity_id === party)
                    .map((v) => (
                        <section key={v.id} id={`voucher-${v.id}`} className={`${panel} scroll-mt-24`}>
                            <h2 className="font-semibold">
                                {v.reference} · {labels[v.kind]} · {fund(v.fund)} · {v.amount.toFixed(3)} ·{' '}
                                {v.entry_date}
                            </h2>
                            <p>
                                {v.entity_id && name(v.entity_id)} {v.description}{' '}
                                {v.destination && ` → ${fund(v.destination)}`}{' '}
                                {matches
                                    .filter(([id]) => id === v.id)
                                    .map(([, key, ref]) => (
                                        <span key={key}>
                                            {' '}
                                            · {fund(key)}: {ref}
                                        </span>
                                    ))}
                                {v.reversed_by && `${t('معكوس', 'Reversed')}: ${v.reason}`}
                            </p>
                            {v.entity_id && !v.reversed_by && (
                                <>
                                    <p>
                                        {t('غير مخصص', 'Unallocated')} · {v.available.toFixed(3)}
                                    </p>
                                    {allocations
                                        .filter(([id]) => id === v.id)
                                        .map(([, doc, amount]) => (
                                            <p key={doc}>
                                                #{doc} · {amount}
                                            </p>
                                        ))}
                                    {approve && v.available > 0 && (
                                        <Form method="post" action={`${url}/allocations`} className={form}>
                                            <input type="hidden" name="voucher_id" value={v.id} />
                                            <input type="hidden" name="expected" value={v.available} />
                                            <label>
                                                {t('الفاتورة', 'Invoice')}
                                                <select required name="invoice_id" className={fieldClass}>
                                                    {invoices
                                                        .filter(
                                                            ([, id, sale, , , open]) =>
                                                                id === v.entity_id &&
                                                                sale === (v.kind === 'receipt') &&
                                                                Number(open) > 0,
                                                        )
                                                        .map(([doc, , , , , open]) => (
                                                            <option key={doc} value={doc}>
                                                                #{doc} · {open}
                                                            </option>
                                                        ))}
                                                </select>
                                            </label>
                                            <label>
                                                {t('المبلغ', 'Amount')}
                                                <input
                                                    required
                                                    name="amount"
                                                    type="number"
                                                    min="0.001"
                                                    step="0.001"
                                                    max={v.available}
                                                    className={fieldClass}
                                                />
                                            </label>
                                            <button className={secondaryButton}>{t('تخصيص', 'Allocate')}</button>
                                        </Form>
                                    )}
                                </>
                            )}
                            {approve && !v.payroll && !v.reversed_by && !matches.some(([id]) => id === v.id) && (
                                <Form action={`${url}/corrections`} method="post" className={form}>
                                    <input type="hidden" name="id" value={v.id} />
                                    <input type="hidden" name="action" value="reverse" />
                                    <label>
                                        {t('سبب العكس', 'Reversal reason')}
                                        <input required name="reason" className={fieldClass} />
                                    </label>
                                    <button className={secondaryButton}>{t('عكس السند', 'Reverse voucher')}</button>
                                </Form>
                            )}
                            {approve &&
                                !v.reversed_by &&
                                [v.fund, v.destination ?? '']
                                    .filter(
                                        (key) =>
                                            key.startsWith('bank') &&
                                            !matches.some(([id, k]) => id === v.id && k === key),
                                    )
                                    .map((key) => (
                                        <Form key={key} action={`${url}/corrections`} method="post" className={form}>
                                            <input type="hidden" name="fund" value={key} />
                                            <strong>{fund(key)}</strong>
                                            <input type="hidden" name="id" value={v.id} />
                                            <input type="hidden" name="action" value="match" />
                                            <label>
                                                {t('مرجع كشف البنك', 'Statement reference')}
                                                <input required name="reason" className={fieldClass} />
                                            </label>
                                            <label>
                                                {t('مبلغ الكشف بإشارته', 'Signed statement amount')}
                                                <input
                                                    name="amount"
                                                    required
                                                    type="number"
                                                    step="0.001"
                                                    className={fieldClass}
                                                />
                                            </label>
                                            <button className={secondaryButton}>{t('مطابقة', 'Match')}</button>
                                        </Form>
                                    ))}
                        </section>
                    ))}
                {approve && (
                    <Form method="post" action={`${url}/corrections`} className={`${panel} ${form}`}>
                        <input type="hidden" name="action" value="journal" />
                        <label>
                            {t('رقم القيد اليدوي', 'Manual journal ID')}
                            <input required type="number" min={1} name="id" className={fieldClass} />
                        </label>
                        <label>
                            {t('السبب', 'Reason')}
                            <input required name="reason" className={fieldClass} />
                        </label>
                        <button className={secondaryButton}>{t('عكس القيد', 'Reverse journal')}</button>
                    </Form>
                )}
                {sources.length > 0 && (
                    <section className={panel}>
                        <h2>{t('مصادر القيود', 'Journal sources')}</h2>
                        {sources.map(([type, id, journal]) => (
                            <Link key={journal} className="block underline" href={`/accounting/entries/${journal}`}>
                                {type} #{id} → #{journal}
                            </Link>
                        ))}
                    </section>
                )}
            </div>
        </PublicLayout>
    );
}
