import { Form, usePage } from '@inertiajs/react';
import { usePermission } from './AccessLink';
import { useLocale } from '../../i18n';
import type { PurchaseOrder, PurchaseOrderItem, SalesOrder, SalesOrderItem } from '../../types/erp';
import { primaryButton, secondaryButton } from '../public/buttons';
import { cardClass, fieldClass } from './styles';

import InvoiceBatch, { InvoicePrint } from './InvoiceBatch';
import type { Editor } from './OrderLines';
export type Doc = {
    classification: string;
    header_id: number | null;
    supplier_ref: string | null;
    tax_date: string;
    breakdown:
        | {
              code: string;
              label: string;
              category: string;
              bucket: string;
              base: string;
              tax: string;
              method: string;
              amount: string;
              included: boolean;
              compound?: boolean;
              position?: number;
              box_id: string;
              refund_box: string;
              deductible: string;
              selection?: { code: string; source: string };
          }[]
        | null;
    id: number;
    sale_id: number | null;
    purchase_id: number | null;
    quantity: number;
    kind: 'invoice' | 'note' | 'return';
    party: string;
    company: string;
    product: string;
    original_id: number | null;
    movement_id: number | null;
    net: number;
    tax: number;
    price: number;
    rate: number;
    discount: number;
    due: string;
    issued: string;
    reason: string | null;
};
type Offers = {
    proposals: {
        id: number;
        reference: string;
        kind: 'request' | 'quote' | 'bid';
        party: string;
        accepted: boolean;
        lines: {
            id: number;
            name: string;
            quantity: number;
            price: string;
            offer?: string;
            spec?: { code: string; charges?: { label: string }[] };
        }[];
    }[];
    vendors: [number, string][];
    prices: [string, number, string][];
};
type Billing = {
    editor: Editor;
    documents: Doc[];
    movements: [number, number, number][];
    warning: boolean;
    rate: string;
    offers: Offers;
};
export function useSaleOffers() {
    return usePage<{ billing: Billing }>().props.billing.offers;
}
type Props = {
    needsQuote?: boolean;
    order: SalesOrder | PurchaseOrder;
    items: (SalesOrderItem | PurchaseOrderItem)[];
    sale: boolean;
    approve: boolean;
};

export default function TradeDocuments({ order, items, sale, approve, needsQuote = false }: Props) {
    const { billing, errors } = usePage<{ billing: Billing }>().props;
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const base = `/${sale ? 'sales' : 'purchases'}/${order.id}`;
    const sum = (list: Doc[]) => list.reduce((n, d) => n + d.quantity, 0);
    const labels = {
        invoice: t('فاتورة', 'Invoice'),
        note: sale ? t('إشعار دائن', 'Credit note') : t('إشعار مدين', 'Debit note'),
        return: t('رد مخزني', 'Stock return'),
        delivery: sale ? t('تسليم', 'Delivery') : t('استلام', 'Receipt'),
    };
    const active = !['draft', 'cancelled'].includes(order.status);
    const draft = order.status === 'draft';
    const edit = usePermission(sale ? 'sales.update' : 'purchases.update');
    const { proposals, vendors } = billing.offers;
    const names = {
        quote: t('عرض سعر', 'Quotation'),
        request: t('طلب شراء', 'Purchase request'),
        bid: t('عرض مورد', 'Supplier bid'),
    };
    function action(line: number, kind: keyof typeof labels, expected: number, remaining: number, original?: number) {
        if (!approve || remaining <= 0) return null;
        const delivery = kind === 'delivery';
        return (
            <details className="my-2">
                <summary className="cursor-pointer underline">
                    {labels[kind]} · {t('المتبقي', 'Remaining')} {remaining}
                </summary>
                <Form
                    action={`${base}/${delivery ? 'status' : 'documents'}`}
                    method="post"
                    className="mt-3 flex flex-wrap items-end gap-3"
                    options={{ preserveScroll: true }}
                >
                    <input type="hidden" name="line_id" value={line} />
                    <input type="hidden" name="expected" value={expected} />
                    {original && <input type="hidden" name="original_id" value={original} />}
                    {delivery ? (
                        <input type="hidden" name="status" value={sale ? 'fulfilled' : 'received'} />
                    ) : (
                        <input type="hidden" name="kind" value={kind} />
                    )}
                    <label>
                        {t('الكمية', 'Quantity')}
                        <input className={fieldClass} name="quantity" type="number" min={1} max={remaining} required />
                    </label>
                    {kind === 'invoice' && (
                        <>
                            <label>
                                {t('خصم %', 'Discount %')}
                                <input
                                    type="number"
                                    name="discount"
                                    step="0.001"
                                    min={0}
                                    max={100}
                                    defaultValue="0"
                                    className={fieldClass}
                                />
                            </label>
                            {!sale && (
                                <label>
                                    {t('سعر المورد إن اختلف', 'Supplier price if different')}
                                    <input type="number" name="price" min={0} step="0.001" className={fieldClass} />
                                </label>
                            )}
                            <span>
                                {t('الضريبة', 'Tax')} {billing.rate}%
                            </span>
                        </>
                    )}
                    {!delivery && (kind !== 'invoice' || !sale) && (
                        <label>
                            {t('سبب الفرق أو الرد', 'Difference or reversal reason')}
                            <input name="reason" required={kind !== 'invoice'} className={fieldClass} />
                        </label>
                    )}
                    <button className={secondaryButton}>
                        {t('تسجيل', 'Record')} · {labels[kind]}
                    </button>
                </Form>
            </details>
        );
    }
    return (
        <>
            {billing.warning && (
                <p role="alert" className="mt-5 text-amber-700">
                    {t(
                        'تجاوزت قيمة الطلبات والفواتير حد الائتمان. يمكنك المتابعة.',
                        'Order and invoice exposure exceeds the credit limit. You may proceed.',
                    )}
                </p>
            )}
            {(proposals.length > 0 || (draft && items.length > 0 && edit)) && (
                <details
                    className={`${cardClass} mt-6 space-y-4 p-6 text-sm`}
                    open={needsQuote || (draft && proposals.length > 0)}
                >
                    <summary className="cursor-pointer font-semibold">
                        {sale
                            ? t('عروض الأسعار', 'Quotations')
                            : t('طلب الشراء وعروض الموردين', 'Purchase request and bids')}
                    </summary>
                    {draft &&
                        Object.entries(errors)
                            .filter(([key]) => !sale || ['reference', 'kind', 'status'].includes(key))
                            .map(([key, value]) => (
                                <p role="alert" key={key}>
                                    {String(value)}
                                </p>
                            ))}
                    {draft &&
                        edit &&
                        (sale ? (['quote'] as const) : (['request', 'bid'] as const)).map((kind) => (
                            <Form
                                key={kind}
                                disableWhileProcessing
                                action={`${base}/proposals`}
                                method="post"
                                resetOnSuccess
                                className={
                                    sale
                                        ? 'grid items-end gap-3 sm:grid-cols-[minmax(0,1fr)_auto]'
                                        : 'grid gap-3 sm:grid-cols-2'
                                }
                            >
                                <input type="hidden" name="kind" value={kind} />
                                <label className="grid gap-1.5">
                                    {sale
                                        ? t('مرجع عرض السعر', 'Quotation reference')
                                        : names[kind] + ' · ' + t('المرجع', 'Reference')}
                                    <input required name="reference" className={fieldClass} />
                                </label>
                                {kind === 'bid' && (
                                    <>
                                        <label>
                                            {t('المورد', 'Supplier')}
                                            <select
                                                className={fieldClass}
                                                name="supplier"
                                                defaultValue={order.entity_id}
                                            >
                                                {vendors.map(([id, name]) => (
                                                    <option key={id} value={id}>
                                                        {name}
                                                    </option>
                                                ))}
                                            </select>
                                        </label>
                                        {items.map((line, i) => (
                                            <label key={line.id}>
                                                {line.inventory_item?.name} · {t('سعر الوحدة', 'Unit price')}
                                                <input type="hidden" name={`prices[${i}][line_id]`} value={line.id} />
                                                <input
                                                    required
                                                    type="number"
                                                    min="0.001"
                                                    step="0.001"
                                                    name={`prices[${i}][price]`}
                                                    className={fieldClass}
                                                />
                                            </label>
                                        ))}
                                    </>
                                )}
                                <button className={sale ? secondaryButton + ' min-h-10' : secondaryButton}>
                                    {sale ? t('حفظ العرض', 'Save quotation') : t('حفظ', 'Save') + ' · ' + names[kind]}
                                </button>
                            </Form>
                        ))}
                    {proposals.map((p) => (
                        <div key={p.id} className="space-y-2 border-t border-divider pt-3">
                            <strong className="block">
                                {names[p.kind]} <bdi>#{p.id}</bdi> · <bdi>{p.reference}</bdi> · <bdi>{p.party}</bdi>{' '}
                                {p.accepted && t('معتمد', 'Accepted')}
                            </strong>
                            {p.lines.map((l) => (
                                <p key={l.id}>
                                    {l.spec?.code} <bdi>{l.name}</bdi> ·{' '}
                                    <bdi dir="ltr">
                                        {l.quantity} × {l.offer ?? l.price}
                                    </bdi>{' '}
                                    {l.spec?.charges?.map((c) => c.label).join(' + ')}
                                </p>
                            ))}
                            {approve && draft && p.kind !== 'request' && (
                                <Form disableWhileProcessing method="post" action={`${base}/status`}>
                                    <input type="hidden" name="proposal_id" value={p.id} />
                                    <input type="hidden" name="status" value={sale ? 'confirmed' : 'ordered'} />
                                    <button
                                        className={
                                            sale ? primaryButton + ' min-h-10 w-full sm:w-auto' : secondaryButton
                                        }
                                    >
                                        {t('اعتماد العرض وتحويله إلى أمر', 'Accept and convert to order')}
                                    </button>
                                </Form>
                            )}
                        </div>
                    ))}
                </details>
            )}
            {active && (
                <section className={`${cardClass} mt-6 space-y-4 p-6 text-sm`}>
                    <h2 className="text-lg font-semibold">
                        {labels.delivery} · {t('الفواتير والمرتجعات', 'Billing and returns')}
                    </h2>
                    {Object.entries(errors).map(([key, value]) => (
                        <p role="alert" key={key} className="text-red-700">
                            {String(value)}
                        </p>
                    ))}
                    {approve && (
                        <InvoiceBatch
                            key={`${order.id}:${billing.documents.length}`}
                            editor={billing.editor}
                            docs={billing.documents}
                            sale={sale}
                            base={base}
                            party={order.entity_id}
                        />
                    )}
                    {billing.documents
                        .filter((d) => d.kind === 'invoice' && (!d.header_id || d.header_id === d.id))
                        .map((d) => (
                            <InvoicePrint
                                key={d.id}
                                docs={billing.documents.filter((x) => (x.header_id ?? x.id) === d.id)}
                            />
                        ))}
                    {items.map((line) => {
                        const docs = billing.documents.filter((d) => (d.sale_id ?? d.purchase_id) === line.id);
                        const billed = sum(docs.filter((d) => d.kind === 'invoice'));
                        return (
                            <article key={line.id} className="space-y-3 border-t border-divider pt-4">
                                <h3 className="font-semibold">
                                    {line.inventory_item?.name} · #{line.id} {line.tag}
                                </h3>
                                <p className="grid grid-cols-2 gap-2 rounded-md bg-ink/5 p-3 lg:grid-cols-3">
                                    <span>
                                        {t('المطلوب', 'Ordered')} {line.quantity}
                                    </span>
                                    <span>
                                        {t('المنفّذ', 'Completed')} {line.delivered}
                                    </span>
                                    <span>
                                        {t('المفوتر', 'Billed')} {billed}
                                    </span>
                                    <span>
                                        {t('مفوتر مقدماً', 'Billed in advance')} {Math.max(0, billed - line.delivered)}
                                    </span>
                                    <span>
                                        {t('متبقي التنفيذ', 'To fulfil')} {line.quantity - line.delivered}
                                    </span>
                                    <span>
                                        {t('متبقي الفوترة', 'To bill')} {line.quantity - billed}
                                    </span>
                                </p>
                                {action(line.id, 'delivery', line.delivered, line.quantity - line.delivered)}
                                {!billing.editor.enabled &&
                                    sale &&
                                    !billing.editor.rows.find((r) => r.id === line.id)?.spec &&
                                    action(line.id, 'invoice', billed, line.quantity - billed)}
                                {billing.movements
                                    .filter((m) => m[1] === line.id)
                                    .map(([id, , qty]) => {
                                        const returned = sum(docs.filter((d) => d.movement_id === id));
                                        return (
                                            <div key={id}>
                                                {labels.delivery} #{id} · {qty} · {t('المردود', 'Returned')} {returned}
                                                {action(line.id, 'return', returned, qty - returned, id)}
                                            </div>
                                        );
                                    })}
                                {docs.map((doc) => {
                                    const corrected = sum(docs.filter((d) => d.original_id === doc.id));
                                    return (
                                        <div key={doc.id} className="border-s-2 border-divider ps-3">
                                            <div id={`doc-${doc.id}`} className="scroll-mt-24 space-y-1">
                                                <h4 className="font-semibold">
                                                    {labels[doc.kind]} <bdi dir="ltr">#{doc.header_id ?? doc.id}</bdi> ·{' '}
                                                    <bdi>{order.order_number}</bdi> · <bdi dir="ltr">{doc.issued}</bdi>
                                                </h4>
                                                <p>
                                                    {doc.company} / {doc.party}
                                                </p>
                                                <p>
                                                    {doc.product} × {doc.quantity} {doc.reason}{' '}
                                                    {(doc.original_id || doc.movement_id) &&
                                                        ` · #${doc.original_id ?? doc.movement_id}`}
                                                </p>
                                                {doc.kind !== 'return' && (
                                                    <>
                                                        <dl className="mt-3 grid gap-x-5 gap-y-2 sm:grid-cols-2">
                                                            {[
                                                                [t('سعر الوحدة', 'Unit price'), doc.price.toFixed(3)],
                                                                [t('الخصم', 'Discount'), `${doc.discount}%`],
                                                                [t('الصافي', 'Net'), doc.net.toFixed(3)],
                                                                [
                                                                    `${t('الضريبة', 'Tax')} (${doc.breakdown?.map((c) => c.label).join(' + ') || (doc.classification === 'disabled' ? t('معطّلة', 'Disabled') : doc.classification === 'legacy' ? t('غير مصنفة', 'Unclassified') : `${doc.rate}%`)})`,
                                                                    doc.tax.toFixed(3),
                                                                ],
                                                                [
                                                                    t('الإجمالي', 'Total'),
                                                                    `${(doc.net + doc.tax).toFixed(3)} OMR`,
                                                                ],
                                                                [t('الاستحقاق', 'Due'), doc.due],
                                                            ].map(([caption, value]) => (
                                                                <div
                                                                    key={caption}
                                                                    className="flex flex-wrap justify-between gap-2 border-b border-divider pb-1"
                                                                >
                                                                    <dt>{caption}</dt>
                                                                    <dd
                                                                        dir="ltr"
                                                                        className="font-semibold tabular-nums"
                                                                    >
                                                                        {value}
                                                                    </dd>
                                                                </div>
                                                            ))}
                                                        </dl>
                                                    </>
                                                )}
                                            </div>
                                            {doc.kind !== 'invoice' && (
                                                <button
                                                    type="button"
                                                    className="underline"
                                                    onClick={() => {
                                                        const target = document.getElementById(`doc-${doc.id}`);
                                                        if (!target) return;
                                                        const copy = target.cloneNode(true) as HTMLElement;
                                                        copy.id = 'trade-print';
                                                        copy.dir = ar ? 'rtl' : 'ltr';
                                                        document.body.append(copy);
                                                        try {
                                                            window.print();
                                                        } finally {
                                                            copy.remove();
                                                        }
                                                    }}
                                                >
                                                    {t('طباعة', 'Print')}
                                                </button>
                                            )}
                                            {doc.kind === 'invoice' &&
                                                action(line.id, 'note', corrected, doc.quantity - corrected, doc.id)}
                                        </div>
                                    );
                                })}
                            </article>
                        );
                    })}
                    <style>{`@media print {body:has(#trade-print)>:not(#trade-print){display:none!important} #trade-print{display:block;color:black;background:white;padding:2cm;line-height:2}}`}</style>
                </section>
            )}
        </>
    );
}
