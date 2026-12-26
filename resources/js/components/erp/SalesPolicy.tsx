import { Form, usePage } from '@inertiajs/react';
import { useState } from 'react';
import { useLocale } from '../../i18n';
import { primaryButton } from '../public/buttons';
import { cardClass, fieldClass } from './styles';

type Rule = {
    id: number;
    customer: number | null;
    item: number | null;
    list_name: string | null;
    discount_limit: number | null;
    quote_required: boolean | null;
};
type Pricing = { rules: Rule[]; prices: [string, number, string][] };
type Choices = [number, string][];
export type PolicyAdmin = { pricing: Pricing; customers: Choices; products: Choices };

export function usePricing() {
    return usePage<{ pricing?: Pricing }>().props.pricing;
}

export function resolvePolicy(pricing: Pricing | undefined, customer: number, item: number) {
    // The server sorts scopes from the most specific to the company default.
    const matches = pricing?.rules.filter((r) => r.customer === null || r.customer === customer);
    const rule = matches?.find((r) => r.item === null || r.item === item);
    const quote = matches?.find((r) => r.quote_required !== null);
    const price = pricing?.prices.find(([name, id]) => name === rule?.list_name && id === item)?.[2];
    return { rule, quote, price };
}

export function PolicyHint({ customer, item }: { customer: number; item: number }) {
    const { rule, quote, price } = resolvePolicy(usePricing(), customer, item);
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    if (!rule && !quote) return null;
    const source = (r: Rule) =>
        r.customer
            ? r.item
                ? t('العميل والصنف', 'Customer and item')
                : t('العميل', 'Customer')
            : r.item
              ? t('الصنف', 'Item')
              : t('الشركة', 'Company');
    return (
        <span className="mt-1 block text-xs leading-6 text-muted">
            {rule && (
                <span className="block">
                    {source(rule)} ·{' '}
                    {rule.list_name ? (
                        <>
                            {rule.list_name} · {price ?? t('السعر غير مسجّل', 'Price missing')}
                        </>
                    ) : (
                        t('سعر قابل للتعديل', 'Editable price')
                    )}
                    {rule.discount_limit !== null && (
                        <>
                            {' '}
                            ·{' '}
                            {t(
                                'موافقة مستقلة إذا تجاوز إجمالي الخصم',
                                'Independent approval above a combined discount of',
                            )}{' '}
                            {rule.discount_limit}%
                        </>
                    )}
                </span>
            )}
            {quote && (
                <span className="block">
                    {source(quote)} ·{' '}
                    {quote.quote_required
                        ? t('عرض سعر مطابق مطلوب', 'Matching quote required')
                        : t('يمكن التأكيد دون إنشاء عرض', 'Quote optional')}
                </span>
            )}
        </span>
    );
}

export function PolicyForm({ admin }: { admin: PolicyAdmin }) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const [customer, setCustomer] = useState(0);
    const [item, setItem] = useState(0);
    const { pricing, customers, products } = admin;
    const saved = pricing.rules.find((r) => (r.customer ?? 0) === customer && (r.item ?? 0) === item);
    const lists = [...new Set(pricing.prices.filter(([, id]) => !item || item === id).map(([name]) => name))];
    const { rule, quote } = resolvePolicy(pricing, customer, item);
    return (
        <Form
            action="/admin/sales-policy"
            method="post"
            className={cardClass + ' space-y-4 p-6 text-sm'}
            options={{ preserveScroll: true }}
            resetOnSuccess={['reason']}
        >
            <h2 className="text-lg font-semibold">{t('سياسة المبيعات', 'Sales policy')}</h2>
            <p className="text-muted">
                {t(
                    'الأولوية للعميل والصنف معًا، ثم العميل، ثم الصنف، ثم الشركة. يحلّ السعر وحد الخصم معًا محل القاعدة الأعم. يسري التغيير فورًا على المسودات.',
                    'Pricing and discount settings apply together, in order of priority by customer and item, customer, item, then company. Changes apply immediately to drafts.',
                )}
            </p>
            <div className="grid gap-3 sm:grid-cols-2">
                <label>
                    {t('العميل', 'Customer')}
                    <select
                        className={fieldClass}
                        name="customer"
                        value={customer || ''}
                        onChange={(e) => setCustomer(Number(e.target.value))}
                    >
                        <option value="">{t('كل العملاء', 'All customers')}</option>
                        {customers.map(([id, name]) => (
                            <option key={id} value={id}>
                                {name}
                            </option>
                        ))}
                    </select>
                </label>
                <label>
                    {t('الصنف', 'Item')}
                    <select
                        className={fieldClass}
                        name="item"
                        value={item || ''}
                        onChange={(e) => setItem(Number(e.target.value))}
                    >
                        <option value="">{t('كل الأصناف', 'All items')}</option>
                        {products.map(([id, name]) => (
                            <option key={id} value={id}>
                                {name}
                            </option>
                        ))}
                    </select>
                </label>
            </div>
            <div key={[customer, item, saved?.id, rule?.id].join('-')} className="grid gap-3">
                <label>
                    {t('قائمة الأسعار الملزمة', 'Mandatory price list')}
                    <select className={fieldClass} name="list_name" defaultValue={rule?.list_name ?? ''}>
                        <option value="">{t('سعر قابل للتعديل', 'Editable price')}</option>
                        {lists.map((n) => (
                            <option key={n}>{n}</option>
                        ))}
                    </select>
                </label>
                <p className="text-muted">
                    {t(
                        'أضف الأسعار من طلب بيع مسودة. لا يمكن حفظ صنف ينقصه سعر في القائمة الملزمة.',
                        'Add prices in a draft sales order. Items missing a mandatory price cannot be saved.',
                    )}
                </p>
                <label>
                    {t(
                        'حد الخصم المجمع لكل سطر (%)، اتركه فارغًا لتعطيل الحد',
                        'Combined discount limit per line (%), blank to disable',
                    )}
                    <input
                        type="number"
                        className={fieldClass}
                        name="discount_limit"
                        min="0"
                        max="100"
                        step="0.001"
                        defaultValue={rule?.discount_limit ?? ''}
                    />
                </label>
                {!item && (
                    <label>
                        {t('عرض السعر قبل التأكيد', 'Quote before confirmation')}
                        <select
                            className={fieldClass}
                            name="quote"
                            defaultValue={saved?.quote_required == null ? '' : saved.quote_required ? 'yes' : 'no'}
                        >
                            <option value="">
                                {customer
                                    ? t('وراثة إعداد الشركة', 'Inherit company setting')
                                    : t('الافتراضي (اختياري)', 'Default (optional)')}
                            </option>
                            <option value="yes">{t('إلزامي', 'Required')}</option>
                            <option value="no">{t('اختياري', 'Optional')}</option>
                        </select>
                    </label>
                )}
                <p className="text-muted">
                    {saved ? t('إعداد مخصص', 'Custom setting') : t('إعداد موروث', 'Inherited setting')} ·{' '}
                    {quote?.quote_required
                        ? t('العرض مطلوب حاليًا', 'Quote currently required')
                        : t('العرض اختياري حاليًا', 'Quote currently optional')}
                </p>
                <label>
                    {t('سبب التغيير', 'Reason for change')}
                    <input name="reason" required maxLength={200} className={fieldClass} />
                </label>
            </div>
            <button name="action" value="save" className={primaryButton}>
                {t('حفظ سياسة المبيعات', 'Save sales policy')}
            </button>
            {saved && (
                <button name="action" value="remove" className="ms-4 underline">
                    {t('إزالة التخصيص', 'Remove override')}
                </button>
            )}
        </Form>
    );
}
