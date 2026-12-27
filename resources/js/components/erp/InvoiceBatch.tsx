import { Form, usePage } from '@inertiajs/react';
import D from 'decimal.js';
import { useState } from 'react';
import { useLocale } from '../../i18n';
import { usePermission } from './AccessLink';
import { fieldClass } from './styles';
import { primaryButton } from '../public/buttons';
import { TaxPicker, live, lineTaxIssue } from './TaxPicker';
import { estimate, LineInput, type Editor } from './OrderLines';
import type { Doc, TradeTerms } from './TradeDocuments';

type BatchProps = {
    editor: Editor;
    terms: TradeTerms;
    docs: Doc[];
    sale: boolean;
    base: string;
    party: number;
};

export default function InvoiceBatch(props: BatchProps) {
    const ar = useLocale() === 'ar';
    const [choice, choose] = useState<number>();
    const { terms, sale } = props;
    const { billing } = usePage<{ billing: { reviews: { lines: { delivery_id?: number | null }[] }[] } }>().props;
    if (terms.invoice !== 'delivery') return <InvoiceForm {...props} />;
    const pending = new Set(billing.reviews.map((review) => review.lines[0]?.delivery_id));
    const ids = Object.keys(terms.deliveries)
        .map(Number)
        .filter((id) => !pending.has(id));
    const delivery = choice && ids.includes(choice) ? choice : ids[0];
    if (!delivery) return null;
    const label = sale ? (ar ? 'التسليم' : 'Delivery') : ar ? 'الاستلام' : 'Receipt';
    return (
        <>
            <label className="mt-3 block">
                {label}
                <select
                    value={delivery}
                    className={fieldClass}
                    onChange={(event) => choose(Number(event.target.value))}
                >
                    {ids.map((id) => (
                        <option key={id} value={id}>
                            {label} #{id} · {Object.keys(terms.deliveries[id]).length} {ar ? 'بنود' : 'lines'}
                        </option>
                    ))}
                </select>
            </label>
            <InvoiceForm key={delivery} {...props} delivery={delivery} />
        </>
    );
}
function InvoiceForm({ editor: e, terms, docs, sale, base, party, delivery }: BatchProps & { delivery?: number }) {
    const whole = terms.invoice === 'order' || delivery !== undefined;
    const ar = useLocale() === 'ar',
        t = (a: string, b: string) => (ar ? a : b);
    const { billing } = usePage<{ billing: { review_invoice_credit: boolean } }>().props;
    const can =
        usePermission(sale ? 'sales.tax_override' : 'purchases.tax_override') && e.issue.selection !== 'automatic';
    const [date, day] = useState(e.today),
        [reference, ref] = useState('');
    const [rows, set] = useState(() =>
        e.rows
            .map((r) => {
                const line = r.id!;
                const p = e.items.find((x) => x.id === r.item)!;
                const expected = docs
                    .filter((d) => d.kind === 'invoice' && (d.sale_id ?? d.purchase_id) === line)
                    .reduce((n, d) => n + d.quantity, 0);
                const remaining =
                    delivery === undefined ? terms.lines[line].invoice : (terms.deliveries[delivery][line] ?? 0);
                const defaults = p.taxes.map(
                    (id) => e.maps.find(([who, from]) => who === party && id === from)?.[2] ?? id,
                );
                const ids = r.spec?.taxes ?? defaults;
                return {
                    r,
                    line,
                    qty: remaining,
                    remaining,
                    expected,
                    price: r.price,
                    ids,
                    defaults,
                    taxes: ids,
                    reason: '',
                    name: r.spec?.description || p.name,
                };
            })
            .filter((x) => x.remaining > 0),
    );
    if (!rows.length) return null;
    const selected = rows.filter((v) => v.qty > 0);
    const review =
        !sale &&
        selected.some(
            (v) =>
                (terms.variance === 'review' && !new D(v.price || 0).eq(v.r.price)) ||
                (e.enabled && terms.tax_review && v.ids.join() !== v.taxes.join()),
        );
    const batch = {
        delivery_id: delivery,
        date,
        reference,
        rows: selected.map((v) => ({
            line: v.line,
            expected: v.expected,
            qty: v.qty,
            price: sale ? null : v.price,
            taxes: e.enabled ? v.taxes : null,
            reason: v.reason,
        })),
    };
    const options = e.taxes.filter((x) => x.side !== 'internal' && x.scope !== 'services' && live(x, date));
    let total = new D(0);
    const buckets = new Map<string, D>();
    const fields = rows.map((v, i) => {
        const change = (patch: Partial<typeof v>) => set(rows.map((row, k) => (i === k ? { ...row, ...patch } : row)));
        const s = v.r.spec;
        const different = v.ids.join() !== v.taxes.join() || !new D(v.price || 0).eq(v.r.price);
        const gross = new D(v.price || 0).times(v.r.qty);
        const amount = (
            s?.fixed
                ? gross.minus(s.discount)
                : gross
                      .times(new D(100).minus(s?.discount || 0))
                      .div(100)
                      .toDecimalPlaces(3)
        ).minus(s?.share || 0);
        const { net, tax, parts } = estimate(amount, new D(v.r.qty), v.taxes, e.taxes, e.enabled, e.legacy);
        const part = (value: D) =>
            value
                .times(v.expected + v.qty)
                .div(v.r.qty)
                .toDecimalPlaces(3)
                .minus(value.times(v.expected).div(v.r.qty).toDecimalPlaces(3));
        const billedTax = parts
            ? parts.reduce((sum, c) => (c.reverse ? sum : sum.plus(part(c.part))), new D(0))
            : part(tax);
        const subtotal = part(net).plus(billedTax);
        if (v.qty > 0)
            for (const c of parts ?? []) {
                const key = c.bucket + (c.reverse ? t(' (احتساب عكسي)', ' (reverse charge)') : '');
                buckets.set(key, (buckets.get(key) ?? new D(0)).plus(part(c.part)));
            }
        total = total.plus(subtotal);
        return (
            <div className="grid items-end gap-3 border-t border-line py-3 sm:grid-cols-2 lg:grid-cols-4" key={v.line}>
                <div className="min-w-0 wrap-anywhere">
                    <strong>
                        {s?.code} {v.name}
                    </strong>
                    <p>
                        {t('المتبقي', 'Remaining')}: {v.remaining}
                    </p>
                    <bdi dir="ltr">{subtotal.toFixed(3)} OMR</bdi>
                    {parts?.length ? (
                        <details data-tax-preview="">
                            <summary className="cursor-pointer underline underline-offset-4">
                                {t('الضريبة', 'Tax')} <bdi>{billedTax.toFixed(3)}</bdi>
                            </summary>
                            {parts.map((c) => (
                                <p key={c.code} className="mt-1 text-xs text-muted">
                                    <bdi>{c.code}</bdi> · {t('الأساس', 'Base')}{' '}
                                    <bdi>{part(c.base.toDecimalPlaces(3)).toFixed(3)}</bdi> ·{' '}
                                    <bdi>{part(c.part).toFixed(3)}</bdi>
                                    {c.reverse && t(' (احتساب عكسي)', ' (reverse charge)')}
                                </p>
                            ))}
                        </details>
                    ) : (
                        <p>
                            {t('الضريبة', 'Tax')} {billedTax.toFixed(3)}
                        </p>
                    )}
                    {s?.tax && !part(new D(s.tax)).eq(billedTax) && (
                        <p className="text-amber-800">
                            {t('فرق الضريبة عن الأمر', 'Tax difference from order')}:{' '}
                            {billedTax.minus(part(new D(s.tax))).toFixed(3)}
                        </p>
                    )}
                </div>
                <label>
                    {t('الكمية للفوترة', 'Quantity to bill')}
                    <LineInput
                        type="number"
                        min={whole ? v.remaining : 0}
                        max={v.remaining}
                        readOnly={whole}
                        step={terms.invoice === 'partial' ? 1 : v.remaining}
                        className={fieldClass}
                        value={v.qty}
                        onChange={(ev) => change({ qty: Number(ev.target.value) })}
                    />
                </label>
                {!sale && (
                    <label>
                        {t('سعر المورد', 'Vendor price')}
                        <LineInput
                            type="number"
                            step=".001"
                            min=".001"
                            required={v.qty > 0}
                            className={fieldClass}
                            value={v.price}
                            onChange={(ev) => change({ price: ev.target.value })}
                        />
                    </label>
                )}
                {e.enabled && (
                    <div>
                        <TaxPicker
                            title={t('ضرائب الفاتورة', 'Invoice taxes')}
                            taxes={options}
                            issue={v.qty > 0 ? lineTaxIssue(v.taxes, e.taxes, date, true, ar, e.issue.allowed) : ''}
                            ids={v.taxes}
                            change={(taxes) => change({ taxes })}
                            disabled={!can}
                        />
                        {can && v.defaults.join() !== v.taxes.join() && (
                            <button
                                type="button"
                                className="me-2 underline"
                                onClick={() => change({ taxes: v.defaults })}
                            >
                                {t('استعادة ضرائب المادة', 'Restore item taxes')}
                            </button>
                        )}
                        {v.ids.join() !== v.taxes.join() && (
                            <button type="button" className="underline" onClick={() => change({ taxes: v.ids })}>
                                {t('استعادة ضرائب الأمر', 'Restore order taxes')}
                            </button>
                        )}
                    </div>
                )}
                {different && (
                    <label>
                        {t('سبب التغيير', 'Change reason')}
                        <LineInput
                            required={v.qty > 0}
                            className={fieldClass}
                            value={v.reason}
                            onChange={(ev) => change({ reason: ev.target.value })}
                        />
                    </label>
                )}
            </div>
        );
    });
    return (
        <details className="my-4 rounded-lg bg-ink/5 p-4" data-batch="">
            <summary className="cursor-pointer font-bold">
                {t('إصدار فاتورة من البنود', 'Invoice selected lines')} · {rows.length}
            </summary>
            <Form
                method="post"
                action={`${base}/documents`}
                className="mt-3 space-y-4"
                options={{ preserveScroll: true }}
            >
                <input type="hidden" name="line_id" value={selected[0]?.line ?? 0} />
                <input type="hidden" name="quantity" value={selected[0]?.qty ?? 0} />
                <input type="hidden" name="expected" value={selected[0]?.expected ?? 0} />
                <input type="hidden" name="kind" value="invoice" />
                {billing.review_invoice_credit && (
                    <label>
                        {t('سبب الاستثناء الائتماني عند التجاوز', 'Credit exception reason if over limit')}
                        <input className={fieldClass} name="credit_reason" maxLength={200} />
                    </label>
                )}
                <input type="hidden" name="batch" value={JSON.stringify(batch)} />
                <p>
                    {whole
                        ? t(
                              'تُفوتر جميع البنود معًا. لا تحرّك الفوترة المخزون.',
                              'Invoice all lines together. Invoicing does not move stock.',
                          )
                        : t(
                              'أدخل صفرًا لتخطي البند. لا تحرّك الفوترة المخزون.',
                              'Set quantity to zero to skip a line. Invoicing does not move stock.',
                          )}
                </p>
                <div className="grid gap-4 sm:grid-cols-2">
                    <label>
                        {t('تاريخ الاستحقاق الضريبي', 'Tax point date')}
                        <LineInput
                            required
                            className={fieldClass}
                            type="date"
                            value={date}
                            max={e.today}
                            onChange={(ev) => day(ev.target.value)}
                        />
                    </label>
                    {!sale && (
                        <label>
                            {t('رقم فاتورة المورد', 'Vendor invoice number')}
                            <LineInput
                                className={fieldClass}
                                required
                                maxLength={100}
                                value={reference}
                                onChange={(ev) => ref(ev.target.value)}
                            />
                        </label>
                    )}
                </div>
                {e.issue.stage === 'single' && (
                    <p className="text-muted">
                        {t(
                            'الإصدار لبند واحد فقط. أدخل صفرًا للبنود الأخرى.',
                            'Only one invoice line is allowed. Set all other quantities to zero.',
                        )}
                    </p>
                )}
                {fields}
                {[...buckets].map(([bucket, amount]) => (
                    <p key={bucket} className="flex flex-wrap justify-between gap-2 text-sm text-muted">
                        <bdi>{bucket}</bdi>
                        <bdi dir="ltr">{amount.toFixed(3)} OMR</bdi>
                    </p>
                ))}
                <div className="flex flex-wrap items-center justify-between gap-3">
                    <strong>
                        {t('الإجمالي التقديري', 'Estimated total')} <bdi dir="ltr">{total.toFixed(3)} OMR</bdi>
                    </strong>
                    <button
                        disabled={!selected.length || (e.issue.stage === 'single' && selected.length > 1)}
                        className={primaryButton}
                    >
                        {review
                            ? t('إرسال الفاتورة للمراجعة', 'Submit invoice for review')
                            : t('إصدار فاتورة واحدة', 'Issue single invoice')}
                    </button>
                </div>
            </Form>
        </details>
    );
}

export function InvoicePrint({ docs }: { docs: Doc[] }) {
    const d = docs[0];
    const locale = useLocale();
    const language = d.document_language ?? locale;
    const ar = language !== 'en';
    const t = (a: string, b: string) => (language === 'bilingual' ? a + ' / ' + b : ar ? a : b);
    const sources: Record<string, string> = {
        order: t('الأمر المعتمد', 'Approved order'),
        invoice: t('تعديل في الفاتورة', 'Invoice override'),
        default: t('الإعداد الافتراضي', 'Default selection'),
    };
    const sum = (key: 'tax' | 'net') => docs.reduce((v, x) => v.plus(x[key]), new D(0));
    const buckets = new Map<string, D>();
    for (const doc of docs)
        for (const c of doc.breakdown ?? []) {
            const k = c.bucket + (c.category === 'reverse' ? t(' (احتساب عكسي)', ' (reverse charge)') : '');
            buckets.set(k, (buckets.get(k) ?? new D(0)).plus(c.tax));
        }
    return (
        <details className="rounded-lg border border-line p-4">
            <summary className="cursor-pointer font-semibold">
                {t('فاتورة', 'Invoice')} <bdi dir="ltr">#{d.invoice_number ?? d.id}</bdi> · {t('عدد البنود', 'Lines')}:{' '}
                {docs.length} · <bdi dir="ltr">{sum('net').plus(sum('tax')).toFixed(3)} OMR</bdi>
            </summary>
            <div
                dir={ar ? 'rtl' : 'ltr'}
                lang={ar ? 'ar' : 'en'}
                id={`sheet-${d.id}`}
                className="my-4 space-y-3 wrap-anywhere"
            >
                <h3 className="text-lg font-bold">
                    {t('فاتورة', 'Invoice')} <bdi dir="ltr">#{d.invoice_number ?? d.id}</bdi>{' '}
                    {d.delivery_id && (
                        <>
                            {' '}
                            · {d.sale_id ? t('التسليم', 'Delivery') : t('الاستلام', 'Receipt')}{' '}
                            <bdi>#{d.delivery_id}</bdi>
                        </>
                    )}
                    {d.supplier_ref && (
                        <>
                            {' '}
                            · <bdi>{d.supplier_ref}</bdi>
                        </>
                    )}
                </h3>
                <p>
                    {d.company} · {d.party}
                </p>
                <p>
                    {t('الإصدار', 'Issued')} <bdi>{d.issued}</bdi> ·{' '}
                    {d.installments ? t('أول استحقاق', 'First due') : t('الاستحقاق', 'Due')} <bdi>{d.due}</bdi> ·{' '}
                    {t('تاريخ الضريبة', 'Tax date')} <bdi>{d.tax_date}</bdi>
                </p>
                {d.installments?.map((part) => (
                    <p key={part.due}>
                        {t('قسط', 'Installment')}{' '}
                        <bdi>
                            {part.due} · {part.amount} OMR
                        </bdi>
                    </p>
                ))}
                {docs.map((x) => (
                    <div className="break-inside-avoid border-t border-line pt-2" key={x.id}>
                        <strong>{x.product}</strong> ·{' '}
                        <bdi>
                            {x.quantity} × {x.price.toFixed(3)}
                        </bdi>{' '}
                        · {t('خصم', 'Discount')} {x.discount}% · {t('الصافي', 'Net')} {x.net.toFixed(3)} ·{' '}
                        {x.breakdown?.length ? (
                            <details data-issued-tax="" className="mt-1">
                                <summary className="cursor-pointer font-medium underline underline-offset-4 print:no-underline">
                                    {t('الضريبة', 'Tax')} <bdi dir="ltr">{x.tax.toFixed(3)} OMR</bdi>
                                </summary>
                                {x.breakdown.map((c) => (
                                    <div key={c.code} className="mt-2 border-s-2 border-line ps-3 text-sm">
                                        <p>
                                            <bdi>{c.code}</bdi> · {c.label !== c.code && <>{c.label} · </>}
                                            <bdi>
                                                {Number(c.amount)}
                                                {c.method === 'fixed' ? ' OMR' : '%'}
                                            </bdi>
                                            {c.included && t(' شامل', ' included')}{' '}
                                            {c.category === 'reverse' && t('احتساب عكسي', 'Reverse charge')}
                                        </p>
                                        <p>
                                            {t('الأساس', 'Base')} <bdi>{Number(c.base).toFixed(3)}</bdi> ·{' '}
                                            {t('الضريبة', 'Tax')} <bdi>{Number(c.tax).toFixed(3)}</bdi>
                                        </p>
                                        <p className="text-muted print:hidden">
                                            {c.selection && (
                                                <>
                                                    {sources[c.selection.source] ?? c.selection.source} ·{' '}
                                                    {c.selection.code !== c.code && (
                                                        <>
                                                            <bdi>{c.selection.code}</bdi> ·{' '}
                                                        </>
                                                    )}
                                                </>
                                            )}
                                            {t('خانة الإقرار', 'Return box')} <bdi>{c.box_id || '—'}</bdi>
                                            {x.purchase_id && (
                                                <>
                                                    {' '}
                                                    · {t('قابل للخصم', 'Deductible')}{' '}
                                                    <bdi>{Number(c.deductible).toFixed(3)}</bdi>
                                                </>
                                            )}
                                        </p>
                                    </div>
                                ))}
                            </details>
                        ) : (
                            <>
                                {t('الضريبة', 'Tax')} {x.tax.toFixed(3)}
                            </>
                        )}
                    </div>
                ))}
                {[...buckets].map(([k, v]) => (
                    <p key={k}>
                        {k}: {v.toFixed(3)}
                    </p>
                ))}
                <p>
                    {t('الصافي', 'Net')} {sum('net').toFixed(3)} · {t('الضريبة', 'Tax')} {sum('tax').toFixed(3)} ·{' '}
                    <strong>
                        {t('الإجمالي', 'Total')} <bdi dir="ltr">{sum('net').plus(sum('tax')).toFixed(3)} OMR</bdi>
                    </strong>
                </p>
            </div>
            <button
                type="button"
                className="underline"
                onClick={() => {
                    const target = document.getElementById(`sheet-${d.id}`)!;
                    const copy = target.cloneNode(true) as HTMLElement;
                    copy.id = 'trade-print';
                    copy.querySelectorAll<HTMLDetailsElement>('details[data-issued-tax]').forEach((details) => {
                        details.open = true;
                    });
                    copy.dir = ar ? 'rtl' : 'ltr';
                    document.body.append(copy);
                    try {
                        window.print();
                    } finally {
                        copy.remove();
                    }
                }}
            >
                {t('طباعة الفاتورة كاملة', 'Print full invoice')}
            </button>
        </details>
    );
}
