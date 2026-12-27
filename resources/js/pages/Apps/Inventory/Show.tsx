import { Form, Head } from '@inertiajs/react';
import { LinkForModule as Link, usePermission } from '../../../components/erp/AccessLink';

import DeleteButton from '../../../components/erp/DeleteButton';
import PageHeader from '../../../components/erp/PageHeader';
import StatCard, { StatGrid } from '../../../components/erp/StatCard';
import { StockFields, StockBalances } from '../../../components/erp/StockFields';
import { useState } from 'react';
import { badgeClass, cardClass, tdClass, thClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import {
    ArrowDownIcon,
    ArrowUpIcon,
    CalculatorIcon,
    ChartIcon,
    PackageIcon,
    PencilIcon,
    PlusIcon,
    TargetIcon,
} from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import SelectField from '../../../components/SelectField';
import StatusBanner from '../../../components/StatusBanner';
import { kindLabel, movementKindLabels } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatAmount, formatDateTime, formatNumber } from '../../../lib/format';
import type { InventoryItem, InventoryMovement } from '../../../types/erp';

interface Props {
    item: InventoryItem;
    movements: InventoryMovement[];
    locations: [number, number | null, number, number][];
    alert_available: boolean;
}

const copy = {
    ar: {
        metaTitle: 'تفاصيل الصنف · المخزون',
        eyebrow: 'بطاقة الصنف',
        description: 'تفاصيل الكمية والتكلفة وحركات المخزون لهذا الصنف.',
        backLabel: 'العودة إلى المخزون',
        edit: 'تعديل الصنف',
        delete: 'حذف',
        deleteConfirm: 'حذف هذا الصنف؟ لا يمكن حذف الأصناف المستخدمة أو ذات الرصيد.',
        statQuantity: 'الكمية المتوفرة',
        statUnitCost: 'تكلفة الوحدة',
        statStockValue: 'قيمة المخزون',
        statReorder: 'حد إعادة الطلب',
        perUnitPrefix: 'لكل',
        statusIn: 'متوفر',
        statusLow: 'مخزون منخفض',
        statusOut: 'نفد المخزون',
        infoTitle: 'بيانات الصنف',
        unitLabel: 'وحدة القياس',
        skuLabel: 'رمز الصنف (SKU)',
        noSku: 'غير محدد',
        notesLabel: 'ملاحظات',
        noNotes: 'لا توجد ملاحظات مسجلة.',
        movementTitle: 'تسجيل حركة مخزون',
        movementSubtitle: 'أضف كمية واردة أو صادرة وسيتم تحديث رصيد الصنف تلقائياً.',
        kindLabel: 'نوع الحركة',
        kindIn: 'إدخال مخزون',
        kindOut: 'إخراج مخزون',
        quantityLabel: 'الكمية',
        quantityHint: 'كمية أكبر من صفر',
        noteLabel: 'ملاحظة',
        notePlaceholder: 'مثال: توريد من المورد، صرف لأمر شغل...',
        optional: 'اختياري',
        record: 'تسجيل الحركة',
        recording: 'جارٍ التسجيل...',
        historyTitle: 'سجل الحركات',
        historySubtitle: 'أحدث حركات الإدخال والإخراج المسجلة لهذا الصنف',
        historyCountLabel: 'عدد الحركات',
        emptyMovementsTitle: 'لا توجد حركات مخزون بعد',
        emptyMovementsText: 'سجّل أول حركة إدخال أو إخراج من النموذج المجاور لتظهر هنا.',
        colDate: 'التاريخ',
        colKind: 'الحركة',
        colQuantity: 'الكمية',
        colNote: 'ملاحظة',
        noNote: '—',
    },
    en: {
        metaTitle: 'Item Details · Inventory',
        eyebrow: 'Item record',
        description: 'Quantity, cost and stock movement details for this item.',
        backLabel: 'Back to inventory',
        edit: 'Edit item',
        delete: 'Delete',
        deleteConfirm: 'Delete this item? Only unused items with zero stock can be deleted.',
        statQuantity: 'Quantity in stock',
        statUnitCost: 'Unit cost',
        statStockValue: 'Stock value',
        statReorder: 'Reorder level',
        perUnitPrefix: 'per',
        statusIn: 'In stock',
        statusLow: 'Low stock',
        statusOut: 'Out of stock',
        infoTitle: 'Item details',
        unitLabel: 'Unit of measure',
        skuLabel: 'SKU',
        noSku: 'Not set',
        notesLabel: 'Notes',
        noNotes: 'No notes recorded.',
        movementTitle: 'Record stock movement',
        movementSubtitle: 'Add an incoming or outgoing quantity and the item balance updates automatically.',
        kindLabel: 'Movement type',
        kindIn: 'Stock in',
        kindOut: 'Stock out',
        quantityLabel: 'Quantity',
        quantityHint: 'A quantity greater than zero',
        noteLabel: 'Note',
        notePlaceholder: 'e.g. Supplier delivery, issued to production...',
        optional: 'Optional',
        record: 'Record movement',
        recording: 'Recording...',
        historyTitle: 'Movement history',
        historySubtitle: 'Latest stock-in and stock-out movements recorded for this item',
        historyCountLabel: 'Movements',
        emptyMovementsTitle: 'No stock movements yet',
        emptyMovementsText: 'Record the first stock-in or stock-out movement using the form next to this list.',
        colDate: 'Date',
        colKind: 'Movement',
        colQuantity: 'Quantity',
        colNote: 'Note',
        noNote: '—',
    },
};

function stockStatus(item: InventoryItem): 'in' | 'low' | 'out' {
    if (item.quantity <= 0) {
        return 'out';
    }

    if (item.quantity <= item.reorder_level) {
        return 'low';
    }

    return 'in';
}

export default function InventoryShow({ item, movements, locations, alert_available }: Props) {
    const canMove = usePermission('inventory.update');
    const [kind, setKind] = useState('in');
    const locale = useLocale();
    const t = copy[locale];
    const status = stockStatus(
        alert_available ? { ...item, quantity: locations.reduce((sum, b) => sum + b[3], 0) } : item,
    );
    const stockValue = Number(item.unit_cost) * item.quantity;
    const statusLabel = status === 'out' ? t.statusOut : status === 'low' ? t.statusLow : t.statusIn;
    const statusTextTone = status === 'out' ? 'text-red-600' : status === 'low' ? 'text-amber-700' : 'text-emerald-700';

    return (
        <>
            <Head title={t.metaTitle} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />

                    <PageHeader
                        backHref="/inventory"
                        backLabel={t.backLabel}
                        eyebrow={t.eyebrow}
                        title={item.name}
                        description={t.description}
                        action={
                            <>
                                <Link href={`/inventory/${item.id}/edit`} className={secondaryButton}>
                                    <PencilIcon className="h-4 w-4" />
                                    {t.edit}
                                </Link>
                                <DeleteButton
                                    action={`/inventory/${item.id}`}
                                    label={t.delete}
                                    confirmMessage={t.deleteConfirm}
                                />
                            </>
                        }
                    />

                    <div className="mt-6">
                        <StatGrid>
                            <StatCard
                                label={t.statQuantity}
                                value={<span dir="ltr">{formatNumber(item.quantity, locale)}</span>}
                                hint={<span className={`font-medium ${statusTextTone}`}>{statusLabel}</span>}
                                icon={<PackageIcon className="h-5 w-5" />}
                                tone={status === 'in' ? 'emerald' : status === 'low' ? 'amber' : 'orange'}
                            />
                            <StatCard
                                label={t.statUnitCost}
                                value={<span dir="ltr">{formatAmount(item.unit_cost, locale)}</span>}
                                hint={`${t.perUnitPrefix} ${item.unit}`}
                                icon={<CalculatorIcon className="h-5 w-5" />}
                                tone="sky"
                            />
                            <StatCard
                                label={t.statStockValue}
                                value={<span dir="ltr">{formatAmount(stockValue, locale)}</span>}
                                hint={`${t.perUnitPrefix} ${item.unit}`}
                                icon={<ChartIcon className="h-5 w-5" />}
                                tone="violet"
                            />
                            <StatCard
                                label={t.statReorder}
                                value={<span dir="ltr">{formatNumber(item.reorder_level, locale)}</span>}
                                hint={item.unit}
                                icon={<TargetIcon className="h-5 w-5" />}
                                tone="neutral"
                            />
                        </StatGrid>
                    </div>

                    <StockBalances item={item} />
                    <div className="mt-6 grid gap-6 lg:grid-cols-[1.35fr_0.65fr]">
                        <section className={`${cardClass} h-fit overflow-hidden`}>
                            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-divider px-5 py-4">
                                <div>
                                    <h2 className="text-base font-semibold text-ink">{t.historyTitle}</h2>
                                    <p className="mt-0.5 text-xs font-medium text-muted">{t.historySubtitle}</p>
                                </div>
                                <span className="rounded-sm bg-soft px-2 py-1 text-xs font-medium text-body">
                                    {t.historyCountLabel}: {formatNumber(movements.length, locale)}
                                </span>
                            </div>

                            {movements.length === 0 ? (
                                <div className="flex flex-col items-center px-6 py-12 text-center">
                                    <span className="flex h-12 w-12 items-center justify-center rounded-lg bg-soft text-muted">
                                        <ArrowDownIcon className="h-5 w-5" />
                                    </span>
                                    <h3 className="mt-4 text-base font-semibold text-ink">{t.emptyMovementsTitle}</h3>
                                    <p className="mt-1.5 max-w-sm text-sm leading-7 text-muted">
                                        {t.emptyMovementsText}
                                    </p>
                                </div>
                            ) : (
                                <div className="overflow-x-auto">
                                    <table className="w-full min-w-[560px] border-collapse">
                                        <thead className="bg-canvas">
                                            <tr className="border-b border-divider">
                                                <th className={thClass}>{t.colDate}</th>
                                                <th className={thClass}>{t.colKind}</th>
                                                <th className={thClass}>{t.colQuantity}</th>
                                                <th className={thClass}>{t.colNote}</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {movements.map((movement) => {
                                                const isIn = movement.kind === 'in';

                                                return (
                                                    <tr
                                                        key={movement.id}
                                                        id={`movement-${movement.id}`}
                                                        className="scroll-mt-24 border-b border-divider last:border-0"
                                                    >
                                                        <td
                                                            className={`${tdClass} text-xs font-semibold whitespace-nowrap text-muted`}
                                                        >
                                                            {formatDateTime(movement.created_at, locale)}
                                                        </td>
                                                        <td className={tdClass}>
                                                            <span
                                                                className={`${badgeClass} ${
                                                                    isIn
                                                                        ? 'bg-emerald-50 text-emerald-700'
                                                                        : 'bg-soft text-body'
                                                                }`}
                                                            >
                                                                {isIn ? (
                                                                    <ArrowDownIcon className="me-1 h-3.5 w-3.5" />
                                                                ) : (
                                                                    <ArrowUpIcon className="me-1 h-3.5 w-3.5" />
                                                                )}
                                                                {kindLabel(movementKindLabels, locale, movement.kind)}
                                                            </span>
                                                        </td>
                                                        <td
                                                            className={`${tdClass} font-semibold ${
                                                                isIn ? 'text-emerald-700' : 'text-body'
                                                            }`}
                                                        >
                                                            <span dir="ltr">
                                                                {isIn ? '+' : '−'}
                                                                {formatNumber(movement.quantity, locale)}
                                                            </span>
                                                        </td>
                                                        <td className={`${tdClass} text-xs text-muted`}>
                                                            {movement.note || t.noNote}
                                                            <div>
                                                                #{movement.warehouse_id} · {movement.tag}{' '}
                                                                {movement.source} {movement.document_id}{' '}
                                                                {movement.line_id && `/ ${movement.line_id}`}
                                                            </div>
                                                            {movement.actor_id && (
                                                                <div>
                                                                    {locale === 'ar' ? 'المستخدم' : 'User'} #
                                                                    {movement.actor_id} · {movement.unit_cost}
                                                                </div>
                                                            )}
                                                        </td>
                                                    </tr>
                                                );
                                            })}
                                        </tbody>
                                    </table>
                                </div>
                            )}
                        </section>

                        <div className="space-y-6">
                            {canMove && (
                                <section className={`${cardClass} p-6`}>
                                    <h2 className="text-base font-semibold text-ink">{t.movementTitle}</h2>
                                    <p className="mt-1 text-xs leading-6 font-semibold text-muted">
                                        {t.movementSubtitle}
                                    </p>

                                    <Form
                                        action={`/inventory/${item.id}/movements`}
                                        method="post"
                                        noValidate
                                        className="mt-5 space-y-5"
                                    >
                                        {({ errors, processing }) => (
                                            <>
                                                <SelectField
                                                    label={t.kindLabel}
                                                    name="kind"
                                                    onChange={(e) => setKind(e.target.value)}
                                                    defaultValue="in"
                                                    error={errors.kind}
                                                >
                                                    <option value="in">{t.kindIn}</option>
                                                    <option value="out">{t.kindOut}</option>
                                                    <option value="transfer">
                                                        {locale === 'ar' ? 'تحويل' : 'Transfer'}
                                                    </option>
                                                </SelectField>
                                                <StockFields
                                                    tracking={item.tracking}
                                                    receive={kind === 'in'}
                                                    transfer={kind === 'transfer'}
                                                />
                                                {item.pack_unit && (
                                                    <label className="flex gap-2 text-sm">
                                                        <input type="checkbox" name="pack" value="1" />
                                                        {item.pack_unit} = {item.pack_size} {item.unit}
                                                    </label>
                                                )}

                                                <FormField
                                                    label={t.quantityLabel}
                                                    name="quantity"
                                                    type="number"
                                                    min={0.000001}
                                                    step="any"
                                                    inputMode="decimal"
                                                    dir="ltr"
                                                    className="text-left"
                                                    placeholder="1"
                                                    error={errors.quantity}
                                                    hint={<span className="text-xs text-muted">{t.quantityHint}</span>}
                                                />

                                                <FormField
                                                    label={t.noteLabel}
                                                    name="note"
                                                    type="text"
                                                    placeholder={t.notePlaceholder}
                                                    error={errors.note}
                                                    hint={<span className="text-xs text-muted">{t.optional}</span>}
                                                />

                                                <button
                                                    type="submit"
                                                    disabled={processing}
                                                    className={`${primaryButton} w-full disabled:cursor-not-allowed disabled:opacity-60 disabled:hover:translate-y-0`}
                                                >
                                                    {processing ? t.recording : t.record}
                                                    {!processing && <PlusIcon className="h-4 w-4" />}
                                                </button>
                                            </>
                                        )}
                                    </Form>
                                </section>
                            )}

                            <section className={`${cardClass} p-6`}>
                                <h2 className="text-base font-semibold text-ink">{t.infoTitle}</h2>
                                <dl className="mt-4 space-y-3">
                                    <div className="flex items-center justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                        <dt className="text-xs font-medium text-muted">{t.unitLabel}</dt>
                                        <dd className="text-sm font-semibold text-ink">{item.unit}</dd>
                                    </div>
                                    <div className="flex items-center justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                        <dt className="text-xs font-medium text-muted">{t.skuLabel}</dt>
                                        <dd className="text-sm font-semibold text-ink">
                                            {item.sku ? <span dir="ltr">{item.sku}</span> : t.noSku}
                                        </dd>
                                    </div>
                                </dl>
                                <div className="mt-3 rounded-md bg-canvas px-4 py-3">
                                    <p className="text-xs font-medium text-muted">{t.notesLabel}</p>
                                    <p className="mt-1.5 text-sm leading-7 text-ink">{item.notes || t.noNotes}</p>
                                </div>
                            </section>
                        </div>
                    </div>
                </section>
            </PublicLayout>
        </>
    );
}
