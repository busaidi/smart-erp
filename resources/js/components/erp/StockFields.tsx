import { Form, usePage } from '@inertiajs/react';
import { useLocale } from '../../i18n';
import type { InventoryItem } from '../../types/erp';
import { usePermission } from './AccessLink';
import { cardClass, fieldClass } from './styles';
import { primaryButton, secondaryButton } from '../public/buttons';

type Locations = [number, string][];
type StockProps = {
    warehouses?: Locations;
    warehouse_rules?: [number, string, string | null, number | null][] | null;
    transfer_method?: string;
    dispatch_key?: string;
    alert_available?: boolean;
    locations?: [number, number | null, number, number][];
    transfers?: [number, number, number, string, number, number][];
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
    const { warehouses = [], transfer_method, dispatch_key } = usePage<StockProps>().props;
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
                    {transfer_method === 'staged'
                        ? t('وجهة التحويل · يلزم تأكيد الاستلام', 'Destination · receipt required')
                        : t('وجهة التحويل', 'Destination')}
                    <input type="hidden" name="method" value={transfer_method} />
                    <input type="hidden" name="request_key" value={dispatch_key} />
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
    const { branches = [], warehouses = [], warehouse_rules, errors } = usePage<StockProps>().props;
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
            {warehouse_rules?.map(([id, reservation, review, minutes]) => (
                <details className="mt-4 border-t border-divider pt-3" key={id}>
                    <summary className="cursor-pointer text-sm font-semibold">
                        {t('سياسة المستودع', 'Warehouse policy')} · {warehouses.find(([key]) => key === id)?.[1]}
                    </summary>
                    <Form
                        action="/warehouses/policy"
                        method="post"
                        disableWhileProcessing
                        className="mt-4 grid gap-4 md:grid-cols-2"
                    >
                        <input type="hidden" name="warehouse_id" value={id} />
                        <label className={label}>
                            {t('حجز الطلبات عند اعتمادها', 'Reservation for new confirmations')}
                            <select className={fieldClass} name="reservation" defaultValue={reservation}>
                                <option value="confirmation">
                                    {t('حجز عند الاعتماد ورفض العجز', 'Reserve on confirmation and reject shortages')}
                                </option>
                                <option value="dispatch">
                                    {t('التحقق عند الصرف دون حجز', 'Check at dispatch without reserving')}
                                </option>
                                <option value="deferred">
                                    {t(
                                        'حجز المتوفر وانتظار التوريد للبند الناقص',
                                        'Reserve in-stock lines and wait for short lines',
                                    )}
                                </option>
                            </select>
                        </label>
                        <label className={label}>
                            {t(
                                'مدة الحجز عند الاعتماد بالدقائق، تُترك فارغة للحجز المستمر',
                                'Reservation in minutes after confirmation, blank for no expiry',
                            )}
                            <input
                                className={fieldClass}
                                type="number"
                                name="hold_minutes"
                                defaultValue={minutes ?? ''}
                                min={1}
                                max={525600}
                            />
                        </label>
                        <label className={label}>
                            {t('مراجع مستقل لفروق الجرد بدءًا من (ر.ع.)', 'Independent count review from (OMR)')}
                            <input
                                name="count_review"
                                type="number"
                                step="0.001"
                                min="0"
                                className={fieldClass}
                                defaultValue={review ?? ''}
                                placeholder={t('الحد العام فقط', 'Company limit only')}
                            />
                        </label>
                        <p className="text-sm text-muted md:col-span-2">
                            {t(
                                'يقتصر انتظار التوريد على الأصناف غير المتتبعة. لا يسمح بالصرف برصيد سالب. يظل حد اعتماد الشركة ساريًا.',
                                'Only untracked items can wait for supply. Issues require stock. The company approval limit still applies.',
                            )}
                        </p>
                        <label className={label}>
                            {t('سبب التغيير', 'Reason for change')}
                            <input className={fieldClass} name="reason" required maxLength={250} />
                        </label>
                        <button className={secondaryButton}>{t('حفظ سياسة المستودع', 'Save warehouse policy')}</button>
                    </Form>
                </details>
            ))}
            {Object.entries(errors)
                .filter(([field]) => !['name', 'item'].includes(field))
                .map(([field, error]) => (
                    <p key={field} role="alert" className="text-red-700">
                        {String(error)}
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
    const {
        balances = [],
        warehouses = [],
        counts = [],
        locations = [],
        transfers = [],
        alert_available,
        errors,
    } = usePage<StockProps>().props;
    const t = useCopy();
    const name = (id: number) => warehouses.find(([key]) => key === id)?.[1];
    const canCount = usePermission('inventory.update');
    const canApprove = usePermission('inventory.approve');
    const available = balances.reduce((sum, b) => (b.expired ? sum : sum + b.quantity - b.reserved), 0);
    return (
        <section className={`${cardClass} mt-6 space-y-4 p-6`}>
            <h2 className="text-lg font-semibold">{t('الرصيد حسب المستودع', 'Stock by warehouse')}</h2>
            {(alert_available ? available : item.quantity) <= item.reorder_level && (
                <p className="text-amber-700">
                    {alert_available
                        ? t('بلغ المتاح حد إعادة الطلب', 'Available stock is at or below the reorder level')
                        : t('بلغ الرصيد الفعلي حد إعادة الطلب', 'Physical stock reached the reorder level')}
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
            {locations.map(
                ([wh, threshold, physical, free]) =>
                    (alert_available ? free : physical) <= (threshold ?? item.reorder_level) && (
                        <p className="text-sm text-amber-700" key={wh}>
                            {name(wh)} · {alert_available ? t('المتاح', 'Available') : t('الفعلي', 'Physical')}{' '}
                            {alert_available ? free : physical} · {t('حد إعادة الطلب', 'Reorder level')}{' '}
                            {threshold ?? item.reorder_level}
                        </p>
                    ),
            )}
            {transfers.map(([id, origin, destination, tag, quantity, received]) => (
                <div key={id} className="space-y-3 border-t border-line pt-4">
                    <h3 className="text-sm font-semibold">
                        {t('في الطريق', 'In transit')} #{id} · {name(origin)} → {name(destination)} · <bdi>{tag}</bdi> ·{' '}
                        {quantity - received} {item.unit}
                    </h3>
                    {canCount && (
                        <Form
                            key={received}
                            action={`/inventory/${item.id}/movements`}
                            method="post"
                            disableWhileProcessing
                            className="grid items-end gap-4 sm:grid-cols-2"
                        >
                            <input type="hidden" name="kind" value="receive_transfer" />
                            <input type="hidden" name="transfer_id" value={id} />
                            <input type="hidden" name="expected" value={received} />
                            <label className={label}>
                                {t('الكمية التي وصلت', 'Quantity received')}
                                <input
                                    className={fieldClass}
                                    type="number"
                                    name="quantity"
                                    required
                                    min="1"
                                    max={quantity - received}
                                    defaultValue={quantity - received}
                                />
                            </label>
                            <button className={primaryButton}>{t('تأكيد الاستلام', 'Confirm receipt')}</button>
                        </Form>
                    )}
                </div>
            ))}
            {canCount && (
                <details>
                    <summary className="cursor-pointer text-sm underline">
                        {t('حد إعادة الطلب لكل مستودع', 'Reorder levels by warehouse')}
                    </summary>
                    <p className="mt-3 text-sm text-muted">
                        {t(
                            'اترك الحقل فارغًا لوراثة حد الصنف. الصفر حد صريح.',
                            'Leave blank to use the item level. Zero is an explicit threshold.',
                        )}
                    </p>
                    {warehouses.map(([wh, title]) => {
                        const threshold = locations.find(([key]) => key === wh)?.[1];
                        return (
                            <Form
                                action={`/inventory/${item.id}/reorder`}
                                method="post"
                                disableWhileProcessing
                                key={wh}
                                className="mt-4 grid items-end gap-4 sm:grid-cols-2"
                            >
                                <input type="hidden" name="warehouse_id" value={wh} />
                                <label className={label}>
                                    {title}
                                    <input
                                        className={fieldClass}
                                        type="number"
                                        name="threshold"
                                        min="0"
                                        placeholder={String(item.reorder_level)}
                                        defaultValue={threshold ?? ''}
                                    />
                                </label>
                                <button className={secondaryButton}>{t('حفظ الحد', 'Save level')}</button>
                            </Form>
                        );
                    })}
                </details>
            )}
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
