import { Form, usePage } from '@inertiajs/react';
import { useLocale } from '../../i18n';
import type { InventoryItem } from '../../types/erp';
import { usePermission } from './AccessLink';
import { cardClass, fieldClass } from './styles';
import { primaryButton, secondaryButton } from '../public/buttons';

type Locations = [number, string][];
type StockProps = {
    warehouses?: Locations;
    branches?: Locations;
    balances?: {
        warehouse_id: number;
        tag: string;
        quantity: number;
        reserved: number;
        expires: string | null;
        expired: boolean;
    }[];
    counts?: [number, number, string, number, number, string][];
};
const label = 'grid gap-2 text-sm';
function useCopy() {
    const ar = useLocale() === 'ar';
    return (a: string, b: string) => (ar ? a : b);
}

export function StockFields({
    tracking,
    receive = false,
    transfer = false,
}: {
    tracking?: InventoryItem['tracking'];
    receive?: boolean;
    transfer?: boolean;
}) {
    const { warehouses = [] } = usePage<StockProps>().props;
    const t = useCopy();
    const options = warehouses.map(([id, name]) => (
        <option key={id} value={id}>
            {name}
        </option>
    ));
    return (
        <>
            <label className={label}>
                {t('المستودع', 'Warehouse')}
                <select name="warehouse_id" className={fieldClass}>
                    {options}
                </select>
            </label>
            {transfer && (
                <label className={label}>
                    {t('وجهة التحويل', 'Destination')}
                    <select name="destination" className={fieldClass}>
                        <option value="">{t('اختر الوجهة', 'Select destination')}</option>
                        {options}
                    </select>
                </label>
            )}
            {tracking && tracking !== 'plain' && (
                <label className={label}>
                    {tracking === 'batch'
                        ? t('رقم الدفعة', 'Batch')
                        : t('الرقم التسلسلي (قطعة واحدة)', 'Serial number (one unit)')}
                    <input name="tag" maxLength={100} required className={fieldClass} />
                </label>
            )}
            {tracking === 'batch' && receive && (
                <label className={label}>
                    {t('تاريخ انتهاء الدفعة', 'Batch expiry')}
                    <input name="expires" type="date" className={fieldClass} />
                </label>
            )}
        </>
    );
}

export function Warehouses() {
    const { branches = [], warehouses = [], errors } = usePage<StockProps>().props;
    const t = useCopy();
    const canCreate = usePermission('inventory.create');
    return (
        <details className={`${cardClass} my-5 p-5`}>
            <summary className="cursor-pointer font-medium">
                {t('المستودعات', 'Warehouses')} ({warehouses.length})
            </summary>
            {warehouses.map(([id, name]) => (
                <p className="mt-3 text-sm" key={id}>
                    #{id} · {name}
                </p>
            ))}
            {canCreate && (
                <Form
                    action="/warehouses"
                    method="post"
                    resetOnSuccess
                    className="mt-5 grid items-end gap-4 sm:grid-cols-3"
                >
                    <label className={label}>
                        {t('الفرع', 'Branch')}
                        <select name="branch_id" className={fieldClass}>
                            {branches.map(([id, name]) => (
                                <option key={id} value={id}>
                                    {name}
                                </option>
                            ))}
                        </select>
                    </label>
                    <label className={label}>
                        {t('اسم المستودع', 'Warehouse name')}
                        <input name="name" required className={fieldClass} />
                    </label>
                    <button className={primaryButton}>{t('إضافة مستودع', 'Add warehouse')}</button>
                </Form>
            )}
            {errors.name && <p role="alert">{errors.name}</p>}
            {errors.item && <p role="alert">{errors.item}</p>}
        </details>
    );
}

export function StockBalances({ item }: { item: InventoryItem }) {
    const { balances = [], warehouses = [], counts = [], errors } = usePage<StockProps>().props;
    const t = useCopy();
    const name = (id: number) => warehouses.find(([key]) => key === id)?.[1];
    const canCount = usePermission('inventory.update');
    const canApprove = usePermission('inventory.approve');
    const available = balances.reduce((sum, b) => (b.expired ? sum : sum + b.quantity - b.reserved), 0);
    return (
        <section className={`${cardClass} mt-6 space-y-4 p-6`}>
            <h2 className="text-lg font-semibold">{t('الرصيد حسب المستودع', 'Stock by warehouse')}</h2>
            {available <= item.reorder_level && (
                <p className="text-amber-700">
                    {t('بلغ المتاح حد إعادة الطلب', 'Available stock is at or below the reorder level')}
                </p>
            )}
            {balances
                .filter((b) => item.tracking === 'plain' || b.tag)
                .map((b) => (
                    <div
                        key={`${b.warehouse_id}:${b.tag}`}
                        className="flex flex-wrap justify-between gap-3 border-t border-line pt-3 text-sm"
                    >
                        <span>
                            {name(b.warehouse_id)} {b.tag} {b.expires} {b.expired && t('منتهي الصلاحية', 'Expired')}
                        </span>
                        <span>
                            {t('فعلي', 'On hand')}: {b.quantity} · {t('محجوز', 'Reserved')}: {b.reserved} ·{' '}
                            {t('متاح', 'Available')}: {b.expired ? 0 : b.quantity - b.reserved} {item.unit}
                        </span>
                    </div>
                ))}
            {canCount && (
                <details>
                    <summary className="cursor-pointer text-sm underline">
                        {t('جرد أو تسجيل تالف', 'Count stock or report damage')}
                    </summary>
                    <Form
                        method="post"
                        action={`/inventory/${item.id}/counts`}
                        className="mt-4 grid items-end gap-4 sm:grid-cols-2"
                    >
                        <StockFields tracking={item.tracking} />
                        <label className={label}>
                            {t('الكمية السليمة الفعلية', 'Counted usable units')}
                            <input type="number" required min={0} name="counted" className={fieldClass} />
                        </label>
                        <label className={label}>
                            {t('سبب الفرق', 'Reason for difference')}
                            <input required name="reason" className={fieldClass} />
                        </label>
                        <button className={secondaryButton}>{t('إرسال للاعتماد', 'Submit for approval')}</button>
                    </Form>
                </details>
            )}
            {counts.map(([id, wh, tag, expected, counted, reason]) => (
                <Form
                    key={id}
                    action={`/inventory/${item.id}/counts/approve`}
                    method="post"
                    className="flex flex-wrap items-center justify-between gap-2 border-t border-line pt-4 text-sm"
                >
                    <input type="hidden" name="count_id" value={id} />
                    <span>
                        {name(wh)} {tag} · {expected} → {counted} · {reason}
                    </span>
                    {canApprove && (
                        <button className={primaryButton}>{t('اعتماد التسوية', 'Approve adjustment')}</button>
                    )}
                </Form>
            ))}
            {Object.values(errors).map((error, i) => (
                <p key={i} role="alert" className="text-red-700">
                    {String(error)}
                </p>
            ))}
        </section>
    );
}
