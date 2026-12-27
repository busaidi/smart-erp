import { Form, usePage } from '@inertiajs/react';
import { usePermission } from './AccessLink';
import { useLocale } from '../../i18n';
import type { PurchaseOrder, PurchaseOrderItem, SalesOrder, SalesOrderItem } from '../../types/erp';
import { primaryButton, secondaryButton } from '../public/buttons';
import { cardClass, fieldClass } from './styles';

import InvoiceBatch, { InvoicePrint } from './InvoiceBatch';
import type { SharedProps } from '../../types';
import type { Editor } from './OrderLines';
export type Doc = {
    installments: { due: string; amount: string }[] | null;
    document_language: 'ar' | 'en' | 'bilingual' | null;
    classification: string;
    header_id: number | null;
    invoice_number: string | null;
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
    delivery_id: number | null;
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
    minimum: number;
    threshold: string | null;
    proposals: {
        id: number;
        reference: string;
        kind: 'request' | 'quote' | 'bid';
        party: string;
        party_id: number;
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
export type TradeTerms = {
    timing: 'either' | 'before_execution' | 'after_execution';
    execution: 'partial' | 'line' | 'order';
    invoice: 'partial' | 'line' | 'order' | 'delivery';
    deliveries: Record<number, Record<number, number>>;
    lines: Record<number, { execution: number; invoice: number }>;
    can_finish: boolean;
    month_end: boolean;
    variance: string;
    tax_review: boolean;
    tolerance: string;
};

type Billing = {
    reviews: {
        id: number;
        by: string;
        actor_id: number;
        date: string;
        reference: string;
        lines: {
            line: number;
            delivery_id?: number | null;
            name: string;
            quantity: number;
            order_price: string;
            price: string;
            order_taxes: number[];
            taxes: number[];
            net: string;
            tax: string;
            reason: string | null;
        }[];
    }[];
    dual: boolean;
    reviewer: [string, number | null, string | null, string | null] | null;
    terms: TradeTerms;
    editor: Editor;
    documents: Doc[];
    movements: [number, number, number][];
    warning: boolean;
    credit_excess: string | null;
    credit_risk: boolean;
    review_invoice_credit: boolean;
    credit_mode: string | null;
    rate: string;
    offers: Offers;
};
export function useTradeTerms() {
    return usePage<{ billing: Billing }>().props.billing.terms;
}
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
    const user = usePage<SharedProps>().props.auth.user;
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
    const { proposals, vendors, minimum } = billing.offers;
    const { terms, editor } = billing;
    const manual = editor.rows.filter((row) => row.spec?.manual);
    const taxNames = (ids: number[]) =>
        ids.map((id) => editor.taxes.find((tax) => tax.id === id)?.code ?? id).join(' + ') || '—';
    const mode = {
        partial: t('جزئي', 'Partial'),
        line: t('بند كامل', 'Entire line'),
        order: t('أمر كامل', 'Entire order'),
        delivery: sale
            ? t('فاتورة لكل تسليم', 'One invoice per delivery')
            : t('فاتورة لكل استلام', 'One invoice per receipt'),
    };
    const timing = {
        either: t('الفوترة قبل التنفيذ أو بعده', 'Invoice before or after fulfilment'),
        before_execution: t('الفاتورة مطلوبة قبل التنفيذ', 'Invoice before fulfilment'),
        after_execution: t('الفوترة بعد التنفيذ فقط', 'Invoice after fulfilment only'),
    };
    const names = {
        quote: t('عرض سعر', 'Quotation'),
        request: t('طلب شراء', 'Purchase request'),
        bid: t('عرض مورد', 'Supplier bid'),
    };
    function action(line: number, kind: keyof typeof labels, expected: number, remaining: number, original?: number) {
        if (!approve || remaining <= 0) return null;
        const delivery = kind === 'delivery';
        const full = delivery ? terms.execution === 'line' : kind === 'invoice' && terms.invoice === 'line';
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
                        <input
                            className={fieldClass}
                            name="quantity"
                            type="number"
                            min={full ? remaining : 1}
                            max={remaining}
                            defaultValue={full ? remaining : undefined}
                            readOnly={full}
                            required
                        />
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
                    {kind === 'invoice' && billing.review_invoice_credit && (
                        <label>
                            {t('سبب الاستثناء الائتماني عند التجاوز', 'Credit exception reason if over limit')}
                            <input className={fieldClass} name="credit_reason" maxLength={200} />
                        </label>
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
            {billing.credit_risk && (
                <p role="alert" className="mt-5 text-amber-700">
                    {t(
                        'قد تتجاوز الفواتير المتبقية حد الائتمان. راجع التحصيل أو حد العميل مع المالية قبل التسليم. يُفحص رصيد الذمم مجددًا عند إصدار الفاتورة.',
                        'Outstanding orders may exceed the credit limit when invoiced. Check collections or the limit with finance before delivery. Receivables are checked again at invoicing.',
                    )}
                </p>
            )}
            {billing.warning && (
                <p role="alert" className="mt-5 text-amber-700">
                    {billing.credit_excess && (
                        <>
                            <span>
                                {t('مبلغ التجاوز', 'Excess')} <bdi>{billing.credit_excess} OMR</bdi>
                            </span>{' '}
                            ·{' '}
                        </>
                    )}
                    {billing.credit_mode === 'block'
                        ? t('تجاوز حد الائتمان يمنع التأكيد.', 'Credit limit exceeded. Confirmation is blocked.')
                        : billing.credit_mode === 'review'
                          ? t(
                                'يتطلب التجاوز موافقًا مستقلًا وسببًا ضمن سقف الاستثناء.',
                                'An independent approver must justify an exception within the configured cap.',
                            )
                          : t('تجاوز حد الائتمان. يمكنك المتابعة.', 'Credit limit exceeded. You may proceed.')}
                </p>
            )}
            {draft && billing.dual && items.length > 0 && (
                <section className={`${cardClass} mt-5 space-y-3 p-5 text-sm`}>
                    <h2 className="text-base font-semibold">{t('المراجعة المستقلة', 'Independent review')}</h2>
                    <p>
                        {t(
                            'عند بلوغ حد الموافقة، يراجع الأمر شخص ثم يعتمده آخر، وكلاهما غير المنشئ. عند غياب الحد تسري المراجعة على كل الأوامر.',
                            'At or above the limit, a reviewer and a separate approver must both be independent of the creator. Without a limit, review applies to all orders.',
                        )}
                    </p>
                    {billing.reviewer && (
                        <p>
                            {t('آخر مراجعة', 'Last review')} · <bdi>{billing.reviewer[0]}</bdi>{' '}
                            {billing.reviewer[1] && <bdi>#{billing.reviewer[1]}</bdi>} ·{' '}
                            {t('أعد المراجعة بعد التعديلات.', 'Review again after changes.')}
                        </p>
                    )}
                    {approve && (
                        <Form
                            method="post"
                            action={`${base}/status`}
                            className="flex flex-wrap gap-2"
                            disableWhileProcessing
                        >
                            {!proposals.length && !needsQuote && (
                                <button name="status" value="review" className={secondaryButton}>
                                    {t('تسجيل المراجعة', 'Record review')}
                                </button>
                            )}
                            {billing.reviewer && (
                                <button name="status" value="withdraw" className={secondaryButton}>
                                    {t('سحب المراجعة وإعادة الأمر للمسودة', 'Withdraw review and return to draft')}
                                </button>
                            )}
                        </Form>
                    )}
                </section>
            )}
            {draft && !sale && minimum > 0 && (
                <p className="mt-4 text-sm text-muted">
                    {t(
                        'الحد الأدنى لعروض موردين مختلفين للمورد الحالي',
                        'Minimum distinct bids for the current supplier',
                    )}{' '}
                    {minimum} · {t('من مبلغ', 'From amount')} <bdi>{billing.offers.threshold} OMR</bdi>{' '}
                    {t('تُراجع شروط المورد المختار عند الاعتماد.', 'The selected supplier’s terms apply at approval.')}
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
                                    {sale && billing.credit_mode === 'review' && (
                                        <label className="block">
                                            {t('سبب الاستثناء الائتماني', 'Credit exception reason')}
                                            <input
                                                name="credit_reason"
                                                maxLength={200}
                                                required
                                                className={fieldClass}
                                            />
                                        </label>
                                    )}
                                    <input type="hidden" name="proposal_id" value={p.id} />
                                    {!sale && p.party_id !== order.entity_id && manual.length > 0 && (
                                        <fieldset className="mb-3 space-y-2 rounded-lg bg-ink/5 p-3">
                                            <legend>
                                                {t(
                                                    'تغيّر المورد، راجع الضرائب اليدوية',
                                                    'Review manual taxes for the new supplier',
                                                )}
                                            </legend>
                                            {manual.map((row) => {
                                                const product = editor.items.find((item) => item.id === row.item);
                                                const ids =
                                                    product?.taxes.map(
                                                        (id) =>
                                                            editor.maps.find(
                                                                ([who, from]) => who === p.party_id && from === id,
                                                            )?.[2] ?? id,
                                                    ) ?? [];
                                                return (
                                                    <p key={row.id}>
                                                        {product?.name} · {t('الحالي', 'Current')}{' '}
                                                        <bdi>{taxNames(row.spec.taxes)}</bdi> ·{' '}
                                                        {t('المقترح', 'Proposed')} <bdi>{taxNames(ids)}</bdi>
                                                    </p>
                                                );
                                            })}
                                            <label className="block">
                                                {t('قرار الضرائب', 'Tax decision')}
                                                <select
                                                    required
                                                    defaultValue={
                                                        billing.reviewer?.[1] === p.id
                                                            ? (billing.reviewer[2] ?? '')
                                                            : ''
                                                    }
                                                    name="tax_choice"
                                                    className={fieldClass}
                                                >
                                                    <option value="">{t('اختر', 'Select')}</option>
                                                    <option value="reset">
                                                        {t('تطبيق قواعد المورد', 'Apply supplier rules')}
                                                    </option>
                                                    <option value="keep">
                                                        {t('إبقاء الاختيار اليدوي', 'Keep manual selection')}
                                                    </option>
                                                </select>
                                            </label>
                                            <label className="block">
                                                {t('سبب القرار', 'Decision reason')}
                                                <input
                                                    name="tax_reason"
                                                    defaultValue={
                                                        billing.reviewer?.[1] === p.id
                                                            ? (billing.reviewer[3] ?? '')
                                                            : ''
                                                    }
                                                    className={fieldClass}
                                                    required
                                                    maxLength={250}
                                                />
                                            </label>
                                        </fieldset>
                                    )}
                                    {billing.dual && (
                                        <button className={secondaryButton} name="status" value="review">
                                            {t('تسجيل مراجعة العرض', 'Review proposal')}
                                        </button>
                                    )}
                                    <button
                                        name="status"
                                        value={sale ? 'confirmed' : 'ordered'}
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
                    <div className="space-y-1 text-muted">
                        <p>
                            {timing[terms.timing]} · {labels.delivery} {mode[terms.execution]} ·{' '}
                            {t('الفوترة', 'Billing')} {mode[terms.invoice]}
                        </p>
                        {editor.agreed_due && (
                            <p>
                                {t('الاستحقاق المتفق عليه', 'Agreed due date')} <bdi>{editor.agreed_due}</bdi>
                            </p>
                        )}
                        {editor.installments.length > 0 && (
                            <p>
                                {t('أقساط الفاتورة', 'Installments')} ·{' '}
                                <bdi>
                                    {editor.installments
                                        .map((part) => part.due + ' (' + part.percent + '%)')
                                        .join(' · ')}
                                </bdi>
                            </p>
                        )}
                        {terms.month_end &&
                            !editor.installments.length &&
                            !editor.agreed_due &&
                            editor.terms === null && (
                                <p>{t('الاستحقاق في نهاية شهر الإصدار', 'Due at the end of the issue month')}</p>
                            )}
                        {terms.tax_review && (
                            <p>
                                {t(
                                    'تعديل ضريبة الفاتورة يتطلب مراجعة مستقلة',
                                    'Invoice tax changes need independent review',
                                )}
                            </p>
                        )}
                        {terms.variance === 'review' && (
                            <p>
                                {t(
                                    'تعديل سعر المورد يتطلب مراجعة مستقلة',
                                    'Supplier price changes need independent review',
                                )}
                            </p>
                        )}
                        {!sale && !['reason', 'review'].includes(terms.variance) && (
                            <p>
                                {terms.variance === 'exact' ? (
                                    t('سعر الوحدة مطابق للأمر', 'Unit price must match the order')
                                ) : (
                                    <>
                                        {t('أقصى فرق لسعر الوحدة', 'Maximum unit price variance')}{' '}
                                        <bdi>
                                            {terms.tolerance}
                                            {terms.variance === 'percent' ? '%' : ' OMR'}
                                        </bdi>
                                    </>
                                )}
                            </p>
                        )}
                    </div>
                    {Object.entries(errors).map(([key, value]) => (
                        <p role="alert" key={key} className="text-red-700">
                            {String(value)}
                        </p>
                    ))}
                    {billing.reviews.map((review) => (
                        <article key={review.id} className="space-y-3 rounded-lg border border-ink/15 p-4">
                            <h3 className="font-bold">
                                {t('بانتظار مراجعة فاتورة المورد', 'Pending supplier invoice review')} ·{' '}
                                <bdi>{review.reference}</bdi>
                                {review.lines[0]?.delivery_id && (
                                    <>
                                        {' '}
                                        · {t('الاستلام', 'Receipt')} <bdi>#{review.lines[0].delivery_id}</bdi>
                                    </>
                                )}
                            </h3>
                            <p>
                                {review.by} · {t('تاريخ الضريبة', 'Tax date')} <bdi>{review.date}</bdi>
                            </p>
                            {review.lines.map((line) => (
                                <div key={line.line} className="space-y-1 border-t border-ink/10 pt-2">
                                    <p className="font-semibold">
                                        {line.name} × {line.quantity}
                                    </p>
                                    <p>
                                        {t('الأمر', 'Order')}{' '}
                                        <bdi>
                                            {line.order_price} · {taxNames(line.order_taxes)}
                                        </bdi>{' '}
                                        / {t('الفاتورة', 'Invoice')}{' '}
                                        <bdi>
                                            {line.price} · {taxNames(line.taxes)}
                                        </bdi>
                                    </p>
                                    <p>
                                        {t('الصافي', 'Net')} <bdi>{line.net}</bdi> · {t('الضريبة', 'Tax')}{' '}
                                        <bdi>{line.tax}</bdi>
                                    </p>
                                    {line.reason && (
                                        <p>
                                            {t('السبب', 'Reason')} · {line.reason}
                                        </p>
                                    )}
                                </div>
                            ))}
                            {approve && (
                                <Form
                                    action={base + '/invoice-reviews'}
                                    method="post"
                                    options={{ preserveScroll: true }}
                                    className="flex flex-wrap gap-2"
                                >
                                    <input type="hidden" name="review_id" value={review.id} />
                                    {user?.id !== review.actor_id && (
                                        <button name="action" value="approve" className={primaryButton}>
                                            {t('اعتماد وإصدار', 'Approve and issue')}
                                        </button>
                                    )}
                                    <button name="action" value="reject" className={secondaryButton}>
                                        {user?.id === review.actor_id
                                            ? t('سحب الطلب', 'Withdraw request')
                                            : t('رفض الفاتورة', 'Reject invoice')}
                                    </button>
                                </Form>
                            )}
                        </article>
                    ))}
                    {approve && editor.issue.stage === 'drafts' && (
                        <p className="text-muted">
                            {t(
                                'إصدار الفواتير الجديدة متوقف. يمكنك مراجعة المستندات السابقة وطباعتها.',
                                'New invoices are paused. Existing documents remain available to review and print.',
                            )}
                        </p>
                    )}
                    {approve && editor.issue.stage !== 'drafts' && (
                        <InvoiceBatch
                            key={`${order.id}:${billing.documents.length}:${billing.movements.length}:${billing.reviews.length}`}
                            terms={terms}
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
                        const limit = terms.lines[line.id];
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
                                <p>
                                    {t('متاح للتنفيذ الآن', 'Available to fulfil now')} {limit.execution} ·{' '}
                                    {t('متاح للفوترة الآن', 'Available to bill now')} {limit.invoice}
                                </p>
                                {terms.execution !== 'order' &&
                                    action(line.id, 'delivery', line.delivered, limit.execution)}
                                {editor.issue.stage !== 'drafts' &&
                                    !billing.editor.enabled &&
                                    sale &&
                                    !billing.editor.rows.find((r) => r.id === line.id)?.spec &&
                                    terms.invoice !== 'order' &&
                                    terms.invoice !== 'delivery' &&
                                    action(line.id, 'invoice', billed, limit.invoice)}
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
                                                    {labels[doc.kind]}{' '}
                                                    <bdi dir="ltr">
                                                        #{doc.invoice_number ?? doc.header_id ?? doc.id}
                                                    </bdi>{' '}
                                                    · <bdi>{order.order_number}</bdi> ·{' '}
                                                    <bdi dir="ltr">{doc.issued}</bdi>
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
