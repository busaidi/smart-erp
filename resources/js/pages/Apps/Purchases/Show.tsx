import { Form, Head, useForm } from '@inertiajs/react';
import { LinkForModule as Link, usePermission } from '../../../components/erp/AccessLink';
import { useSavedLines } from '../../../components/erp/OrderLines';
import { useState } from 'react';

import DeleteButton from '../../../components/erp/DeleteButton';
import PageHeader from '../../../components/erp/PageHeader';
import StatCard, { StatGrid } from '../../../components/erp/StatCard';
import { StockFields } from '../../../components/erp/StockFields';
import { badgeClass, cardClass, fieldClass, tdClass, thClass, thEndClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import {
    ChartIcon,
    CheckIcon,
    ClockIcon,
    PackageIcon,
    PencilIcon,
    PlusIcon,
    TruckIcon,
} from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import SelectField from '../../../components/SelectField';
import StatusBanner from '../../../components/StatusBanner';
import TradeDocuments, { useTradeTerms } from '../../../components/erp/TradeDocuments';
import { kindLabel, purchaseStatusLabels } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatAmount, formatDate, formatNumber } from '../../../lib/format';
import type { InventoryItem, PurchaseOrder, PurchaseOrderItem, PurchaseOrderStatus } from '../../../types/erp';

interface Props {
    order: PurchaseOrder;
    items: PurchaseOrderItem[];
    expense_split: 'manual' | 'quantity' | 'value' | 'weight';
    expense_revision: string;
    inventory: InventoryItem[];
    total: string;
}

const statusTone: Record<string, string> = {
    draft: 'bg-soft text-body',
    ordered: 'bg-soft text-body',
    received: 'bg-emerald-50 text-emerald-700',
    cancelled: 'bg-red-50 text-red-700',
};

const dangerButton =
    'inline-flex items-center justify-center gap-2 rounded-md border border-red-200 bg-red-50 px-5 py-3 text-sm font-medium text-red-700 transition duration-200  hover:border-red-300 hover:bg-red-100 focus:outline-none focus-visible:ring-2 focus-visible:ring-red-500/30 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas disabled:cursor-not-allowed disabled:opacity-60 disabled:hover:translate-y-0';

const copy = {
    ar: {
        metaTitle: 'تفاصيل أمر الشراء',
        eyebrow: 'أمر شراء',
        description: 'تفاصيل أمر الشراء والبنود والإجمالي وحالة الطلب.',
        backLabel: 'العودة إلى المشتريات',
        edit: 'تعديل الأمر',
        delete: 'حذف',
        deleteConfirm: 'هل أنت متأكد من حذف أمر الشراء هذا؟ سيتم حذف بنوده أيضاً.',
        statTotal: 'إجمالي الأمر',
        statItems: 'عدد البنود',
        statQuantity: 'إجمالي الكميات',
        statDate: 'تاريخ الطلب',
        itemsTitle: 'بنود الطلب',
        itemsSubtitle: 'الأصناف والكميات والتكاليف المسجلة في هذا الأمر',
        itemsCountLabel: 'بند',
        emptyItemsTitle: 'لا توجد بنود بعد',
        emptyItemsDraftText: 'أضف أول بند من النموذج أدناه لبدء بناء أمر الشراء.',
        emptyItemsLockedText: 'لم تُضف أي بنود إلى هذا الطلب.',
        colItem: 'الصنف',
        colQuantity: 'الكمية',
        colUnitCost: 'تكلفة الوحدة',
        colLineTotal: 'الإجمالي',
        colActions: 'الإجراءات',
        totalLabel: 'إجمالي الأمر',
        removeItem: 'حذف البند',
        removeItemConfirm: 'هل تريد حذف هذا البند من أمر الشراء؟',
        noSku: 'بدون رمز',
        addItemTitle: 'إضافة بند',
        addItemSubtitle: 'اختر صنفاً من المخزون وحدد الكمية وتكلفة الوحدة. يمكن تعديل البنود أثناء المسودة فقط.',
        itemLabel: 'الصنف',
        itemHint: 'من أصناف المخزون',
        quantityLabel: 'الكمية',
        quantityHint: 'أكبر من صفر',
        unitCostLabel: 'تكلفة الوحدة',
        unitCostHint: 'تُملأ تلقائياً من تكلفة الصنف ويمكن تعديلها',
        addItem: 'إضافة البند',
        adding: 'جارٍ الإضافة...',
        noInventoryTitle: 'لا توجد أصناف في المخزون',
        noInventoryText: 'أضف صنفاً واحداً على الأقل إلى المخزون قبل إضافة بنود لأمر الشراء.',
        goToInventory: 'إضافة صنف',
        detailsTitle: 'بيانات الطلب',
        supplierLabel: 'المورد',
        statusLabel: 'الحالة',
        orderDateLabel: 'تاريخ الطلب',
        emailLabel: 'البريد الإلكتروني',
        phoneLabel: 'الهاتف',
        addressLabel: 'العنوان',
        notesLabel: 'ملاحظات',
        notSet: 'غير محدد',
        noNotes: 'لا توجد ملاحظات.',
        statusTitle: 'تحديث حالة الطلب',
        statusSubtitleDraft: 'اعتمد الطلب لتأكيده مع المورد، أو ألغِه ما دام مسودة.',
        statusSubtitleOrdered: 'استلم الطلب لإضافة الكميات إلى المخزون وتسجيل حركات الإدخال.',
        statusSubtitleLocked: 'لا توجد إجراءات إضافية متاحة لهذه الحالة.',
        statusFlow: 'التدفق: مسودة ← معتمد ← مستلم',
        markOrderedLabel: 'اعتماد الطلب',
        receiveLabel: 'استلام الطلب',
        cancelLabel: 'إلغاء الطلب',
        updating: 'جارٍ التحديث...',
    },
    en: {
        metaTitle: 'Purchase Order Details',
        eyebrow: 'Purchase order',
        description: 'Purchase order details, line items, total and order status.',
        backLabel: 'Back to purchases',
        edit: 'Edit order',
        delete: 'Delete',
        deleteConfirm: 'Are you sure you want to delete this purchase order? Its line items will be deleted too.',
        statTotal: 'Order total',
        statItems: 'Line items',
        statQuantity: 'Total quantity',
        statDate: 'Order date',
        itemsTitle: 'Order items',
        itemsSubtitle: 'Items, quantities and costs recorded on this order',
        itemsCountLabel: 'items',
        emptyItemsTitle: 'No line items yet',
        emptyItemsDraftText: 'Add the first item using the form below to start building this purchase order.',
        emptyItemsLockedText: 'No line items were added to this order.',
        colItem: 'Item',
        colQuantity: 'Quantity',
        colUnitCost: 'Unit cost',
        colLineTotal: 'Total',
        colActions: 'Actions',
        totalLabel: 'Order total',
        removeItem: 'Remove item',
        removeItemConfirm: 'Remove this line item from the purchase order?',
        noSku: 'No SKU',
        addItemTitle: 'Add line item',
        addItemSubtitle:
            'Pick an inventory item and set the quantity and unit cost. Items can only be changed while the order is a draft.',
        itemLabel: 'Item',
        itemHint: 'From inventory items',
        quantityLabel: 'Quantity',
        quantityHint: 'Greater than zero',
        unitCostLabel: 'Unit cost',
        unitCostHint: 'Pre-filled from the item cost and editable',
        addItem: 'Add item',
        adding: 'Adding...',
        noInventoryTitle: 'No inventory items yet',
        noInventoryText: 'Add at least one item to inventory before adding line items to a purchase order.',
        goToInventory: 'Add item',
        detailsTitle: 'Order details',
        supplierLabel: 'Supplier',
        statusLabel: 'Status',
        orderDateLabel: 'Order date',
        emailLabel: 'Email',
        phoneLabel: 'Phone',
        addressLabel: 'Address',
        notesLabel: 'Notes',
        notSet: 'Not set',
        noNotes: 'No notes.',
        statusTitle: 'Update order status',
        statusSubtitleDraft:
            'Mark the order as ordered to confirm it with the supplier, or cancel it while it is still a draft.',
        statusSubtitleOrdered: 'Receive the order to add quantities to stock and record stock-in movements.',
        statusSubtitleLocked: 'No further actions are available for this status.',
        statusFlow: 'Workflow: Draft → Ordered → Received',
        markOrderedLabel: 'Mark as ordered',
        receiveLabel: 'Receive order',
        cancelLabel: 'Cancel order',
        updating: 'Updating...',
    },
};

type Copy = (typeof copy)['ar'];

interface Transition {
    status: PurchaseOrderStatus;
    label: string;
    primary: boolean;
}

function AddItemForm({ orderId, inventory, t }: { orderId: number; inventory: InventoryItem[]; t: Copy }) {
    const [selectedItemId, setSelectedItemId] = useState(inventory[0]?.id ?? 0);
    const [unitCost, setUnitCost] = useState(inventory[0]?.unit_cost ?? '');
    const ar = useLocale() === 'ar';

    const selectItem = (id: number) => {
        setSelectedItemId(id);

        const item = inventory.find((candidate) => candidate.id === id);

        if (item) {
            setUnitCost(item.unit_cost);
        }
    };

    return (
        <section className={`${cardClass} p-6`}>
            <h2 className="text-base font-semibold text-ink">{t.addItemTitle}</h2>
            <p className="mt-1 text-xs leading-6 font-semibold text-muted">{t.addItemSubtitle}</p>

            <Form action={`/purchases/${orderId}/items`} method="post" noValidate className="mt-5 space-y-5">
                {({ errors, processing }) => (
                    <>
                        <SelectField
                            label={t.itemLabel}
                            name="inventory_item_id"
                            value={selectedItemId}
                            onChange={(event) => selectItem(Number(event.target.value))}
                            error={errors.inventory_item_id}
                            hint={<span className="text-xs text-muted">{t.itemHint}</span>}
                        >
                            {inventory.map((item) => (
                                <option key={item.id} value={item.id}>
                                    {item.name}
                                    {item.sku ? ` (${item.sku})` : ''}
                                </option>
                            ))}
                        </SelectField>

                        <StockFields
                            key={selectedItemId}
                            receive
                            tracking={inventory.find((i) => i.id === selectedItemId)?.tracking}
                        />
                        {['warehouse_id', 'tag', 'expires'].map(
                            (k) =>
                                errors[k] && (
                                    <p key={k} role="alert" className="text-red-700">
                                        {errors[k]}
                                    </p>
                                ),
                        )}
                        <FormField
                            name="expenses"
                            label={
                                ar
                                    ? 'شحن وجمارك البند (تضاف إلى تكلفة المخزون فقط)'
                                    : 'Freight and duties for this line (inventory cost only)'
                            }
                            defaultValue="0"
                            error={errors.expenses}
                        />
                        <div className="grid gap-5 sm:grid-cols-2">
                            <FormField
                                label={t.quantityLabel}
                                name="quantity"
                                type="number"
                                min={1}
                                step={1}
                                inputMode="numeric"
                                dir="ltr"
                                className="text-left"
                                defaultValue={1}
                                placeholder="1"
                                error={errors.quantity}
                                hint={<span className="text-xs text-muted">{t.quantityHint}</span>}
                            />

                            <FormField
                                label={t.unitCostLabel}
                                name="unit_cost"
                                type="text"
                                inputMode="decimal"
                                dir="ltr"
                                className="text-left"
                                value={unitCost}
                                onChange={(event) => setUnitCost(event.target.value)}
                                placeholder="0.00"
                                error={errors.unit_cost}
                                hint={<span className="text-xs text-muted">{t.unitCostHint}</span>}
                            />
                        </div>

                        {errors.status && (
                            <p
                                role="alert"
                                className="rounded-md border border-red-200 bg-red-50 px-4 py-3 text-xs leading-6 font-semibold text-red-700"
                            >
                                {errors.status}
                            </p>
                        )}

                        <button
                            type="submit"
                            disabled={processing}
                            className={`${primaryButton} w-full disabled:cursor-not-allowed disabled:opacity-60 disabled:hover:translate-y-0`}
                        >
                            {processing ? t.adding : t.addItem}
                            {!processing && <PlusIcon className="h-4 w-4" />}
                        </button>
                    </>
                )}
            </Form>
        </section>
    );
}

export default function PurchasesShow({ order, items, inventory, total, expense_split, expense_revision }: Props) {
    const { specs, fullEditor } = useSavedLines();
    const locale = useLocale();
    const t = copy[locale];
    const tr = (ar: string, en: string) => (locale === 'ar' ? ar : en);
    const statusForm = useForm({ status: '' });
    const statusLabel = kindLabel(purchaseStatusLabels, locale, order.status);
    const isDraft = usePermission('purchases.update') && order.status === 'draft';
    const canApprove = usePermission('purchases.approve');
    const totalQuantity = items.reduce((sum, item) => sum + item.quantity, 0);

    const transitions: Transition[] = [];
    const terms = useTradeTerms();

    if (order.status === 'draft') {
        if (items.length) transitions.push({ status: 'ordered', label: t.markOrderedLabel, primary: true });
        transitions.push({ status: 'cancelled', label: t.cancelLabel, primary: false });
    } else if (order.status === 'ordered') {
        if (items.length && terms.can_finish)
            transitions.push({ status: 'received', label: t.receiveLabel, primary: true });
        transitions.push({ status: 'cancelled', label: t.cancelLabel, primary: false });
    }

    const statusSubtitle =
        order.status === 'draft'
            ? t.statusSubtitleDraft
            : order.status === 'ordered'
              ? t.statusSubtitleOrdered
              : t.statusSubtitleLocked;

    const changeStatus = (status: PurchaseOrderStatus) => {
        statusForm.clearErrors();
        statusForm.transform(() => ({ status }));
        statusForm.post(`/purchases/${order.id}/status`, { preserveScroll: true });
    };

    return (
        <>
            <Head title={t.metaTitle} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />

                    <PageHeader
                        backHref="/purchases"
                        backLabel={t.backLabel}
                        eyebrow={t.eyebrow}
                        title={order.order_number}
                        description={t.description}
                        action={
                            <>
                                {isDraft && (
                                    <Link href={`/purchases/${order.id}/edit`} className={secondaryButton}>
                                        <PencilIcon className="h-4 w-4" />
                                        {t.edit}
                                    </Link>
                                )}
                                {(order.status === 'draft' || order.status === 'cancelled') && (
                                    <DeleteButton
                                        action={`/purchases/${order.id}`}
                                        label={t.delete}
                                        confirmMessage={t.deleteConfirm}
                                    />
                                )}
                            </>
                        }
                    />

                    <TradeDocuments sale={false} order={order} items={items} approve={canApprove} />
                    {isDraft && items.length > 0 && expense_split !== 'manual' && (
                        <details className={`${cardClass} mt-6 p-5`}>
                            <summary className="cursor-pointer font-semibold">
                                {tr('توزيع مصاريف الشحن والجمارك', 'Allocate freight and customs')} ·{' '}
                                {expense_split === 'quantity'
                                    ? tr('بالكمية', 'By quantity')
                                    : expense_split === 'weight'
                                      ? tr('بالوزن', 'By weight')
                                      : tr('بصافي القيمة', 'By net value')}
                            </summary>
                            <Form
                                method="post"
                                action={`/purchases/${order.id}/expenses`}
                                disableWhileProcessing
                                className="mt-4 grid gap-4 md:grid-cols-2"
                            >
                                {({ errors }) => (
                                    <>
                                        <p className="text-sm text-muted md:col-span-2">
                                            {tr(
                                                'سيستبدل التوزيع مصاريف البنود الحالية دون تغيير سعر المورد. أعد التوزيع عند تعديل البنود.',
                                                'Allocation replaces line expenses and retains supplier prices. Reallocate after changing the lines.',
                                            )}
                                        </p>
                                        <input type="hidden" name="basis" value={expense_split} />
                                        <input type="hidden" name="revision" value={expense_revision} />
                                        {expense_split === 'weight' &&
                                            items.map((line, index) => (
                                                <label key={line.id} className="grid gap-2 text-sm">
                                                    {index + 1}. {line.inventory_item?.name ?? line.inventory_item_id} ·{' '}
                                                    {tr('وزن البند بالكيلوغرام', 'Total line weight (kg)')}
                                                    <input
                                                        className={fieldClass}
                                                        type="number"
                                                        step="0.000001"
                                                        min="0.000001"
                                                        name="weights[]"
                                                        required
                                                    />
                                                </label>
                                            ))}
                                        <FormField
                                            type="number"
                                            step="0.001"
                                            min="0"
                                            name="total"
                                            label={tr('إجمالي المصاريف (ر.ع.)', 'Total expenses (OMR)')}
                                            required
                                        />
                                        <button className={secondaryButton}>
                                            {tr('توزيع واستبدال المصاريف', 'Allocate and replace expenses')}
                                        </button>
                                        {Object.values(errors).map((error, i) => (
                                            <p role="alert" className="text-sm text-red-700" key={i}>
                                                {String(error)}
                                            </p>
                                        ))}
                                    </>
                                )}
                            </Form>
                        </details>
                    )}
                    <div className="mt-6">
                        <StatGrid>
                            <StatCard
                                label={t.statTotal}
                                value={<span dir="ltr">{formatAmount(total, locale)}</span>}
                                icon={<ChartIcon className="h-5 w-5" />}
                                tone="amber"
                            />
                            <StatCard
                                label={t.statItems}
                                value={<span dir="ltr">{formatNumber(items.length, locale)}</span>}
                                icon={<PackageIcon className="h-5 w-5" />}
                                tone="violet"
                            />
                            <StatCard
                                label={t.statQuantity}
                                value={<span dir="ltr">{formatNumber(totalQuantity, locale)}</span>}
                                icon={<TruckIcon className="h-5 w-5" />}
                                tone="sky"
                            />
                            <StatCard
                                label={t.statDate}
                                value={<span>{formatDate(order.order_date, locale)}</span>}
                                icon={<ClockIcon className="h-5 w-5" />}
                                tone="emerald"
                            />
                        </StatGrid>
                    </div>

                    <div className="mt-6 grid grid-cols-1 gap-6 lg:grid-cols-[minmax(0,1.35fr)_minmax(0,0.65fr)]">
                        <div className="min-w-0 space-y-6">
                            <section className={`${cardClass} overflow-hidden`}>
                                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-divider px-5 py-4">
                                    <div>
                                        <h2 className="text-base font-semibold text-ink">{t.itemsTitle}</h2>
                                        <p className="mt-0.5 text-xs font-medium text-muted">{t.itemsSubtitle}</p>
                                    </div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="rounded-sm bg-soft px-2 py-1 text-xs font-medium text-body">
                                            {formatNumber(items.length, locale)} {t.itemsCountLabel}
                                        </span>
                                        <span className={`${badgeClass} ${statusTone[order.status] ?? ''}`}>
                                            {statusLabel}
                                        </span>
                                    </div>
                                </div>

                                {items.length === 0 ? (
                                    <div className="flex flex-col items-center px-6 py-12 text-center">
                                        <span className="flex h-12 w-12 items-center justify-center rounded-lg bg-soft text-muted">
                                            <PackageIcon className="h-5 w-5" />
                                        </span>
                                        <h3 className="mt-4 text-base font-semibold text-ink">{t.emptyItemsTitle}</h3>
                                        <p className="mt-1.5 max-w-sm text-sm leading-7 text-muted">
                                            {isDraft ? t.emptyItemsDraftText : t.emptyItemsLockedText}
                                        </p>
                                    </div>
                                ) : (
                                    <div className="overflow-x-auto">
                                        <table className="w-full min-w-[640px] border-collapse">
                                            <thead className="bg-canvas">
                                                <tr className="border-b border-divider">
                                                    <th className={thClass}>{t.colItem}</th>
                                                    <th className={thClass}>{t.colQuantity}</th>
                                                    <th className={thClass}>{t.colUnitCost}</th>
                                                    <th className={thClass}>{t.colLineTotal}</th>
                                                    {isDraft && !fullEditor && (
                                                        <th className={thEndClass}>{t.colActions}</th>
                                                    )}
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {items.map((item) => {
                                                    const spec = specs.get(item.id);
                                                    const lineTotal =
                                                        spec?.total ?? Number(item.unit_cost) * item.quantity;

                                                    return (
                                                        <tr
                                                            key={item.id}
                                                            className="border-b border-divider last:border-0"
                                                        >
                                                            <td className={tdClass}>
                                                                <Link
                                                                    href={`/inventory/${item.inventory_item_id}`}
                                                                    className="font-semibold text-ink transition hover:text-ink"
                                                                >
                                                                    {item.inventory_item?.name ??
                                                                        `#${item.inventory_item_id}`}{' '}
                                                                    · #{item.warehouse_id} {item.tag}
                                                                    {Number(item.expenses) > 0 && ` + ${item.expenses}`}
                                                                </Link>
                                                                <p className="mt-0.5 text-xs font-medium text-muted">
                                                                    {spec && (
                                                                        <span className="block">
                                                                            {spec.code} · {spec.description} ·{' '}
                                                                            {spec.charges
                                                                                ?.map((c) => c.label)
                                                                                .join(' + ')}{' '}
                                                                            · {locale === 'ar' ? 'الضريبة' : 'Tax'}{' '}
                                                                            {Number(spec.tax ?? 0).toFixed(3)}
                                                                        </span>
                                                                    )}
                                                                    {item.inventory_item?.sku ? (
                                                                        <span dir="ltr">{item.inventory_item.sku}</span>
                                                                    ) : (
                                                                        t.noSku
                                                                    )}
                                                                </p>
                                                            </td>
                                                            <td className={`${tdClass} font-medium`}>
                                                                <span dir="ltr">
                                                                    {formatNumber(item.quantity, locale)}
                                                                </span>
                                                            </td>
                                                            <td className={tdClass}>
                                                                <span dir="ltr">
                                                                    {formatAmount(item.unit_cost, locale)}
                                                                </span>
                                                            </td>
                                                            <td className={`${tdClass} font-semibold text-ink`}>
                                                                <span dir="ltr">{formatAmount(lineTotal, locale)}</span>
                                                            </td>
                                                            {isDraft && !fullEditor && (
                                                                <td className={tdClass}>
                                                                    <div className="flex items-center justify-end">
                                                                        <DeleteButton
                                                                            action={`/purchases/${order.id}/items/${item.id}`}
                                                                            label={t.removeItem}
                                                                            confirmMessage={t.removeItemConfirm}
                                                                        />
                                                                    </div>
                                                                </td>
                                                            )}
                                                        </tr>
                                                    );
                                                })}
                                            </tbody>
                                            <tfoot className="bg-canvas">
                                                <tr className="border-t border-divider">
                                                    <td
                                                        colSpan={3}
                                                        className="px-4 py-3.5 text-end text-sm font-medium text-muted"
                                                    >
                                                        {t.totalLabel}
                                                    </td>
                                                    <td className={`${tdClass} font-semibold text-ink`}>
                                                        <span dir="ltr">{formatAmount(total, locale)}</span>
                                                    </td>
                                                    {isDraft && !fullEditor && <td className={tdClass} />}
                                                </tr>
                                            </tfoot>
                                        </table>
                                    </div>
                                )}
                            </section>

                            {isDraft && (
                                <>
                                    {inventory.length === 0 ? (
                                        <section
                                            className={`${cardClass} flex flex-col items-center px-6 py-10 text-center`}
                                        >
                                            <span className="flex h-12 w-12 items-center justify-center rounded-lg bg-soft text-body">
                                                <PackageIcon className="h-5 w-5" />
                                            </span>
                                            <h3 className="mt-4 text-base font-semibold text-ink">
                                                {t.noInventoryTitle}
                                            </h3>
                                            <p className="mt-1.5 max-w-sm text-sm leading-7 text-muted">
                                                {t.noInventoryText}
                                            </p>
                                            <Link href="/inventory/create" className={`${primaryButton} mt-5`}>
                                                <PlusIcon className="h-4 w-4" />
                                                {t.goToInventory}
                                            </Link>
                                        </section>
                                    ) : fullEditor ? (
                                        <Link href={`/purchases/${order.id}/edit`} className={secondaryButton}>
                                            {locale === 'ar' ? 'إضافة وتعديل البنود' : 'Add or edit lines'}
                                        </Link>
                                    ) : (
                                        <AddItemForm key={order.id} orderId={order.id} inventory={inventory} t={t} />
                                    )}
                                </>
                            )}
                        </div>

                        <div className="space-y-6">
                            <section className={`${cardClass} p-6`}>
                                <h2 className="text-base font-semibold text-ink">{t.statusTitle}</h2>
                                <p className="mt-1 text-xs leading-6 font-semibold text-muted">{statusSubtitle}</p>
                                {order.status !== 'received' && order.status !== 'cancelled' && (
                                    <p className="mt-1 text-xs leading-6 font-semibold text-muted">{t.statusFlow}</p>
                                )}

                                {statusForm.errors.status && (
                                    <p
                                        role="alert"
                                        className="mt-4 rounded-md border border-red-200 bg-red-50 px-4 py-3 text-xs leading-6 font-semibold text-red-700"
                                    >
                                        {statusForm.errors.status}
                                    </p>
                                )}

                                {canApprove && transitions.length > 0 && (
                                    <div className="mt-4 flex flex-col gap-2.5">
                                        {transitions.map((transition) => (
                                            <button
                                                key={transition.status}
                                                type="button"
                                                onClick={() => changeStatus(transition.status)}
                                                disabled={statusForm.processing}
                                                className={`${
                                                    transition.primary ? primaryButton : dangerButton
                                                } w-full disabled:cursor-not-allowed disabled:opacity-60 disabled:hover:translate-y-0`}
                                            >
                                                {statusForm.processing ? (
                                                    t.updating
                                                ) : (
                                                    <>
                                                        {transition.label}
                                                        {transition.primary && <CheckIcon className="h-4 w-4" />}
                                                    </>
                                                )}
                                            </button>
                                        ))}
                                    </div>
                                )}
                            </section>

                            <section className={`${cardClass} p-6`}>
                                <h2 className="text-base font-semibold text-ink">{t.detailsTitle}</h2>
                                <dl className="mt-4 space-y-3">
                                    <div className="flex items-center justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                        <dt className="text-xs font-medium text-muted">{t.statusLabel}</dt>
                                        <dd>
                                            <span className={`${badgeClass} ${statusTone[order.status] ?? ''}`}>
                                                {statusLabel}
                                            </span>
                                        </dd>
                                    </div>
                                    <div className="flex items-center justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                        <dt className="text-xs font-medium text-muted">{t.orderDateLabel}</dt>
                                        <dd className="text-sm font-semibold text-ink">
                                            {formatDate(order.order_date, locale)}
                                        </dd>
                                    </div>
                                    <div className="flex items-center justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                        <dt className="text-xs font-medium text-muted">{t.supplierLabel}</dt>
                                        <dd className="text-sm font-semibold text-ink">
                                            {order.entity?.name ?? t.notSet}
                                        </dd>
                                    </div>
                                    {order.entity?.email && (
                                        <div className="flex items-center justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                            <dt className="text-xs font-medium text-muted">{t.emailLabel}</dt>
                                            <dd className="text-sm font-semibold text-ink">
                                                <a
                                                    href={`mailto:${order.entity.email}`}
                                                    dir="ltr"
                                                    className="transition hover:text-ink"
                                                >
                                                    {order.entity.email}
                                                </a>
                                            </dd>
                                        </div>
                                    )}
                                    {order.entity?.phone && (
                                        <div className="flex items-center justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                            <dt className="text-xs font-medium text-muted">{t.phoneLabel}</dt>
                                            <dd className="text-sm font-semibold text-ink">
                                                <a
                                                    href={`tel:${order.entity.phone}`}
                                                    dir="ltr"
                                                    className="transition hover:text-ink"
                                                >
                                                    {order.entity.phone}
                                                </a>
                                            </dd>
                                        </div>
                                    )}
                                    {order.entity?.address && (
                                        <div className="flex items-start justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                            <dt className="text-xs font-medium text-muted">{t.addressLabel}</dt>
                                            <dd className="text-end text-sm font-semibold text-ink">
                                                {order.entity.address}
                                            </dd>
                                        </div>
                                    )}
                                </dl>
                                <div className="mt-3 rounded-md bg-canvas px-4 py-3">
                                    <p className="text-xs font-medium text-muted">{t.notesLabel}</p>
                                    <p className="mt-1.5 text-sm leading-7 text-ink">{order.notes || t.noNotes}</p>
                                </div>
                            </section>
                        </div>
                    </div>
                </section>
            </PublicLayout>
        </>
    );
}
