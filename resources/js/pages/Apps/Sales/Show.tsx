import { usePricing, resolvePolicy, PolicyHint } from '../../../components/erp/SalesPolicy';
import { Form, Head, useForm } from '@inertiajs/react';
import { LinkForModule as Link, usePermission } from '../../../components/erp/AccessLink';
import { useState } from 'react';
import { useSavedLines } from '../../../components/erp/OrderLines';

import DeleteButton from '../../../components/erp/DeleteButton';
import PageHeader from '../../../components/erp/PageHeader';
import StatCard, { StatGrid } from '../../../components/erp/StatCard';
import { StockFields } from '../../../components/erp/StockFields';
import { badgeClass, cardClass, tdClass, thClass, thEndClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import {
    ChartIcon,
    CheckIcon,
    ClockIcon,
    PackageIcon,
    PencilIcon,
    PlusIcon,
    ShoppingCartIcon,
} from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import SelectField from '../../../components/SelectField';
import StatusBanner from '../../../components/StatusBanner';
import TradeDocuments, { useSaleOffers, useTradeTerms } from '../../../components/erp/TradeDocuments';
import { kindLabel, salesStatusLabels } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatAmount, formatDate, formatNumber } from '../../../lib/format';
import type { InventoryItem, SalesOrder, SalesOrderItem, SalesOrderStatus } from '../../../types/erp';

interface Props {
    billing: { credit_mode: string | null };
    can_cancel: boolean;
    can_delete: boolean;
    order: SalesOrder;
    items: SalesOrderItem[];
    inventory: Pick<InventoryItem, 'id' | 'name' | 'sku' | 'tracking'>[];
    total: string;
}

const statusTone: Record<string, string> = {
    draft: 'bg-soft text-body',
    confirmed: 'bg-soft text-body',
    fulfilled: 'bg-emerald-50 text-emerald-700',
    cancelled: 'bg-red-50 text-red-700',
};

const dangerButton =
    'inline-flex items-center justify-center gap-2 rounded-md border border-red-200 bg-red-50 px-5 py-3 text-sm font-medium text-red-700 transition duration-200  hover:border-red-300 hover:bg-red-100 focus:outline-none focus-visible:ring-2 focus-visible:ring-red-500/30 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas disabled:cursor-not-allowed disabled:opacity-60 disabled:hover:translate-y-0';

const copy = {
    ar: {
        metaTitle: 'تفاصيل أمر البيع',
        eyebrow: 'أمر بيع',
        description: 'تفاصيل أمر البيع والبنود والإجمالي وحالة الطلب.',
        backLabel: 'العودة إلى المبيعات',
        edit: 'تعديل الأمر',
        delete: 'حذف',
        deleteConfirm: 'هل أنت متأكد من حذف أمر البيع هذا؟ سيتم حذف بنوده أيضاً.',
        statTotal: 'إجمالي الأمر (ر.ع.)',
        statItems: 'عدد البنود',
        statQuantity: 'إجمالي الكميات',
        statDate: 'تاريخ الطلب',
        itemsTitle: 'بنود الطلب',
        itemsSubtitle: 'الأصناف والكميات والأسعار المسجلة في هذا الأمر',
        itemsCountLabel: 'بند',
        emptyItemsTitle: 'لا توجد بنود بعد',
        emptyItemsDraftText: 'أضف أول بند من النموذج أدناه لبدء بناء أمر البيع.',
        emptyItemsLockedText: 'لم تُضف أي بنود إلى هذا الطلب.',
        colItem: 'الصنف',
        colQuantity: 'الكمية',
        colUnitPrice: 'سعر الوحدة',
        colLineTotal: 'الإجمالي',
        colActions: 'الإجراءات',
        totalLabel: 'إجمالي الأمر',
        removeItem: 'حذف البند',
        removeItemConfirm: 'هل تريد حذف هذا البند من أمر البيع؟',
        noSku: 'بدون رمز',
        addItemTitle: 'إضافة بند',
        addItemSubtitle: 'اختر صنفاً من المخزون وحدد الكمية وسعر الوحدة. يمكن تعديل البنود أثناء المسودة فقط.',
        itemLabel: 'الصنف',
        itemHint: 'من أصناف المخزون',
        quantityLabel: 'الكمية',
        quantityHint: 'أكبر من صفر',
        unitPriceLabel: 'سعر الوحدة',
        listPriceHint: 'من القائمة الملزمة',
        unitPriceHint: 'أدخل سعر البيع المتفق عليه للوحدة',
        addItem: 'إضافة البند',
        adding: 'جارٍ الإضافة...',
        noInventoryTitle: 'لا توجد أصناف في المخزون',
        noInventoryText: 'أضف صنفاً واحداً على الأقل إلى المخزون قبل إضافة بنود لأمر البيع.',
        goToInventory: 'إضافة صنف',
        detailsTitle: 'بيانات الطلب',
        customerLabel: 'العميل',
        statusLabel: 'الحالة',
        orderDateLabel: 'تاريخ الطلب',
        emailLabel: 'البريد الإلكتروني',
        phoneLabel: 'الهاتف',
        addressLabel: 'العنوان',
        notesLabel: 'ملاحظات',
        notSet: 'غير محدد',
        noNotes: 'لا توجد ملاحظات.',
        statusSubtitleDraft: 'أكّد الطلب لتثبيت البنود، أو ألغِه ما دام مسودة.',
        statusSubtitleConfirmed: 'نفّذ الطلب لخصم الكميات من المخزون وتسجيل حركات الإخراج.',
        statusSubtitleLocked: 'لا توجد إجراءات إضافية متاحة لهذه الحالة.',
        confirmLabel: 'تأكيد الطلب',
        fulfillLabel: 'تنفيذ الطلب',
        cancelLabel: 'إلغاء الطلب',
        updating: 'جارٍ التحديث...',
    },
    en: {
        metaTitle: 'Sales Order Details',
        eyebrow: 'Sales order',
        description: 'Sales order details, line items, total and order status.',
        backLabel: 'Back to sales',
        edit: 'Edit order',
        delete: 'Delete',
        deleteConfirm: 'Are you sure you want to delete this sales order? Its line items will be deleted too.',
        statTotal: 'Order total (OMR)',
        statItems: 'Line items',
        statQuantity: 'Total quantity',
        statDate: 'Order date',
        itemsTitle: 'Order items',
        itemsSubtitle: 'Items, quantities and prices recorded on this order',
        itemsCountLabel: 'items',
        emptyItemsTitle: 'No line items yet',
        emptyItemsDraftText: 'Add the first item using the form below to start building this sales order.',
        emptyItemsLockedText: 'No line items were added to this order.',
        colItem: 'Item',
        colQuantity: 'Quantity',
        colUnitPrice: 'Unit price',
        colLineTotal: 'Total',
        colActions: 'Actions',
        totalLabel: 'Order total',
        removeItem: 'Remove item',
        removeItemConfirm: 'Remove this line item from the sales order?',
        noSku: 'No SKU',
        addItemTitle: 'Add line item',
        addItemSubtitle:
            'Pick an inventory item and set the quantity and unit price. Items can only be changed while the order is a draft.',
        itemLabel: 'Item',
        itemHint: 'From inventory items',
        quantityLabel: 'Quantity',
        quantityHint: 'Greater than zero',
        unitPriceLabel: 'Unit price',
        listPriceHint: 'From mandatory list',
        unitPriceHint: 'Enter the agreed selling price per unit',
        addItem: 'Add item',
        adding: 'Adding...',
        noInventoryTitle: 'No inventory items yet',
        noInventoryText: 'Add at least one item to inventory before adding line items to a sales order.',
        goToInventory: 'Add item',
        detailsTitle: 'Order details',
        customerLabel: 'Customer',
        statusLabel: 'Status',
        orderDateLabel: 'Order date',
        emailLabel: 'Email',
        phoneLabel: 'Phone',
        addressLabel: 'Address',
        notesLabel: 'Notes',
        notSet: 'Not set',
        noNotes: 'No notes.',
        statusSubtitleDraft: 'Confirm the order to lock its items, or cancel it while it is still a draft.',
        statusSubtitleConfirmed: 'Fulfill the order to deduct quantities from stock and record stock-out movements.',
        statusSubtitleLocked: 'No further actions are available for this status.',
        confirmLabel: 'Confirm order',
        fulfillLabel: 'Fulfill order',
        cancelLabel: 'Cancel order',
        updating: 'Updating...',
    },
};

type Copy = (typeof copy)['ar'];

interface Transition {
    status: SalesOrderStatus;
    label: string;
    primary: boolean;
}

function PriceList({ orderId, inventory }: Pick<Props, 'inventory'> & { orderId: number }) {
    const ar = useLocale() === 'ar';
    const [item, setItem] = useState(inventory[0].id);
    const prices = useSaleOffers().prices.filter(([, id]) => id === item);
    return (
        <details className={cardClass + ' p-5'}>
            <summary className="cursor-pointer text-base font-semibold text-ink">
                {ar ? 'إدارة قوائم الأسعار' : 'Manage price lists'}
            </summary>
            <p className="mt-2 text-sm leading-6 text-muted">
                {ar
                    ? 'اختر الصنف وأدخل اسم قائمة جديدة أو موجودة. لن تتغير أسعار بنود الطلب تلقائيًا.'
                    : 'Choose an item and enter a new or existing list name. Order lines keep their current prices.'}
            </p>
            <Form
                method="post"
                action={`/sales/${orderId}/prices`}
                className="mt-4 grid gap-4"
                options={{ preserveScroll: true }}
                resetOnSuccess={['price', 'list_name']}
            >
                {({ errors, processing, recentlySuccessful }) => (
                    <>
                        <SelectField
                            label={ar ? 'الصنف' : 'Item'}
                            name="item_id"
                            value={item}
                            onChange={(e) => setItem(Number(e.target.value))}
                            error={errors.item_id}
                            disabled={processing}
                        >
                            {inventory.map((i) => (
                                <option key={i.id} value={i.id}>
                                    {i.name}
                                    {i.sku ? ' · ' + i.sku : ''}
                                </option>
                            ))}
                        </SelectField>
                        {prices.length > 0 && (
                            <ul className="flex flex-wrap gap-2 text-xs">
                                {prices.map(([name, , price]) => (
                                    <li key={name} className="rounded-md bg-soft px-3 py-2 text-body">
                                        <bdi>{name}</bdi> · <bdi>{price}</bdi>
                                    </li>
                                ))}
                            </ul>
                        )}
                        <div key={item} className="grid gap-4 sm:grid-cols-2">
                            <FormField
                                label={ar ? 'اسم القائمة' : 'List name'}
                                name="list_name"
                                list="sale-lists"
                                maxLength={80}
                                required
                                error={errors.list_name}
                            />
                            <datalist id="sale-lists">
                                {prices.map(([name]) => (
                                    <option key={name} value={name} />
                                ))}
                            </datalist>
                            <FormField
                                label={ar ? 'سعر البيع' : 'Selling price'}
                                name="price"
                                type="number"
                                dir="ltr"
                                min="0.001"
                                max="9999999999.999"
                                step="0.001"
                                required
                                error={errors.price}
                            />
                        </div>
                        <div className="flex flex-wrap items-center gap-3">
                            <button className={secondaryButton} disabled={processing}>
                                {ar ? 'حفظ السعر' : 'Save price'}
                            </button>
                            {recentlySuccessful && (
                                <span role="status" className="text-sm text-body">
                                    {ar ? 'تم حفظ السعر' : 'Price saved'}
                                </span>
                            )}
                        </div>
                    </>
                )}
            </Form>
        </details>
    );
}

function AddItemForm({
    orderId,
    customer,
    inventory,
    t,
}: {
    customer: number;
    orderId: number;
    inventory: Props['inventory'];
    t: Copy;
}) {
    const [selectedItemId, setSelectedItemId] = useState(inventory[0]?.id ?? 0);
    const [unitPrice, setUnitPrice] = useState('');
    const { rule, price: requiredPrice } = resolvePolicy(usePricing(), customer, selectedItemId);
    const prices = useSaleOffers().prices.filter(([, id]) => id === selectedItemId);
    const selectItem = (id: number) => {
        setSelectedItemId(id);

        setUnitPrice('');
    };

    return (
        <section className={`${cardClass} p-6`}>
            <h2 className="text-base font-semibold text-ink">{t.addItemTitle}</h2>
            <p className="mt-1 text-xs leading-6 font-semibold text-muted">{t.addItemSubtitle}</p>

            <Form action={`/sales/${orderId}/items`} method="post" noValidate className="mt-5 space-y-5">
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
                        <PolicyHint customer={customer} item={selectedItemId} />
                        {!rule?.list_name &&
                            prices.map(([name, , price]) => (
                                <button
                                    type="button"
                                    key={name}
                                    onClick={() => setUnitPrice(price)}
                                    className="me-3 text-sm underline"
                                >
                                    {name} · {price}
                                </button>
                            ))}

                        <StockFields
                            key={selectedItemId}
                            tracking={inventory.find((i) => i.id === selectedItemId)?.tracking}
                        />
                        {['warehouse_id', 'tag'].map(
                            (k) =>
                                errors[k] && (
                                    <p key={k} role="alert" className="text-red-700">
                                        {errors[k]}
                                    </p>
                                ),
                        )}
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
                                label={t.unitPriceLabel}
                                name="unit_price"
                                type="text"
                                inputMode="decimal"
                                dir="ltr"
                                className="text-left"
                                readOnly={!!rule?.list_name}
                                value={rule?.list_name ? (requiredPrice ?? '') : unitPrice}
                                onChange={(event) => setUnitPrice(event.target.value)}
                                placeholder="0.00"
                                error={errors.unit_price}
                                hint={
                                    <span className="text-xs text-muted">
                                        {rule?.list_name ? t.listPriceHint : t.unitPriceHint}
                                    </span>
                                }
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

export default function SalesShow({ billing, order, items, inventory, total, can_cancel, can_delete }: Props) {
    const { specs, fullEditor } = useSavedLines();
    const locale = useLocale();
    const t = copy[locale];
    const statusForm = useForm({ status: '', credit_reason: '' });
    const statusLabel = kindLabel(salesStatusLabels, locale, order.status);
    const isDraft = usePermission('sales.update') && order.status === 'draft';
    const canApprove = usePermission('sales.approve');
    const hasQuotes = useSaleOffers().proposals.length > 0;
    const { quote } = resolvePolicy(usePricing(), order.entity_id, 0);
    const needsQuote = order.status === 'draft' && items.length > 0 && (hasQuotes || quote?.quote_required === true);
    const totalQuantity = items.reduce((sum, item) => sum + item.quantity, 0);

    const transitions: Transition[] = [];
    const terms = useTradeTerms();

    if (order.status === 'draft') {
        if (items.length && !needsQuote)
            transitions.push({ status: 'confirmed', label: t.confirmLabel, primary: true });
    } else if (order.status === 'confirmed') {
        if (items.length && terms.can_finish)
            transitions.push({ status: 'fulfilled', label: t.fulfillLabel, primary: true });
    }

    if (can_cancel) transitions.push({ status: 'cancelled', label: t.cancelLabel, primary: false });
    const statusSubtitle =
        order.status === 'draft'
            ? t.statusSubtitleDraft
            : order.status === 'confirmed'
              ? t.statusSubtitleConfirmed
              : t.statusSubtitleLocked;

    const quoteHint = hasQuotes
        ? locale === 'ar'
            ? 'لتأكيد الطلب، اعتمد العرض المطابق للبنود من قسم عروض الأسعار.'
            : 'To confirm the order, accept the matching quotation below.'
        : locale === 'ar'
          ? 'يلزم حفظ عرض سعر للعميل ثم اعتماده لتأكيد الطلب.'
          : 'A saved and accepted customer quotation is required to confirm this order.';

    const changeStatus = (status: SalesOrderStatus) => {
        statusForm.clearErrors();
        statusForm.transform(({ credit_reason }) => ({ status, credit_reason }));
        statusForm.post(`/sales/${order.id}/status`, { preserveScroll: true });
    };

    return (
        <>
            <Head title={t.metaTitle} />

            <PublicLayout workspace>
                <section className="page-container py-7 wrap-anywhere sm:py-10">
                    <StatusBanner />

                    <PageHeader
                        backHref="/sales"
                        backLabel={t.backLabel}
                        eyebrow={t.eyebrow}
                        title={order.order_number}
                        description={t.description}
                        action={
                            <>
                                {isDraft && (
                                    <Link href={`/sales/${order.id}/edit`} className={secondaryButton}>
                                        <PencilIcon className="h-4 w-4" />
                                        {t.edit}
                                    </Link>
                                )}
                                {can_delete && (
                                    <DeleteButton
                                        action={`/sales/${order.id}`}
                                        label={t.delete}
                                        confirmMessage={t.deleteConfirm}
                                    />
                                )}
                            </>
                        }
                    />

                    <div className="mt-6">
                        <StatGrid>
                            <StatCard
                                label={t.statTotal}
                                value={<span dir="ltr">{formatAmount(total, locale)}</span>}
                                icon={<ChartIcon className="h-5 w-5" />}
                                tone="orange"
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
                                icon={<ShoppingCartIcon className="h-5 w-5" />}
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
                    <section
                        className={`${cardClass} mt-5 flex flex-col gap-4 p-5 sm:flex-row sm:items-center sm:justify-between`}
                    >
                        <div>
                            <div className="flex flex-wrap items-center gap-3">
                                <h2 className="text-base font-semibold text-ink">{t.statusLabel}</h2>
                                <span className={`${badgeClass} ${statusTone[order.status]}`}>{statusLabel}</span>
                            </div>
                            {(needsQuote || (canApprove && transitions.length > 0)) && (
                                <p className="mt-2 text-sm text-muted">{needsQuote ? quoteHint : statusSubtitle}</p>
                            )}
                            {order.status === 'confirmed' && !can_cancel && (
                                <p className="mt-2 text-sm text-muted">
                                    {locale === 'ar'
                                        ? 'الطلب مرتبط بتسليم أو فاتورة. للتصحيح استخدم المرتجع أو الإشعار الدائن.'
                                        : 'A delivery or invoice prevents cancellation. Use a return or credit note to correct this order.'}
                                </p>
                            )}
                            {!needsQuote &&
                                canApprove &&
                                order.status === 'draft' &&
                                billing.credit_mode === 'review' && (
                                    <FormField
                                        label={locale === 'ar' ? 'سبب الاستثناء الائتماني' : 'Credit exception reason'}
                                        name="credit_reason"
                                        value={statusForm.data.credit_reason}
                                        onChange={(event) => statusForm.setData('credit_reason', event.target.value)}
                                        maxLength={200}
                                    />
                                )}
                            {statusForm.errors.status && (
                                <p
                                    role="alert"
                                    className="mt-4 rounded-md border border-red-200 bg-red-50 px-4 py-3 text-xs leading-6 font-semibold text-red-700"
                                >
                                    {statusForm.errors.status}
                                </p>
                            )}
                        </div>
                        {canApprove && transitions.length > 0 && (
                            <div className="flex shrink-0 flex-col gap-2.5 md:flex-row">
                                {transitions.map((transition) => (
                                    <button
                                        key={transition.status}
                                        type="button"
                                        onClick={() => changeStatus(transition.status)}
                                        disabled={statusForm.processing}
                                        className={`${
                                            transition.primary
                                                ? primaryButton
                                                : needsQuote
                                                  ? 'self-end rounded-sm px-3 py-2 text-sm text-red-700 hover:bg-red-50 focus-visible:ring-2'
                                                  : dangerButton
                                        } disabled:cursor-not-allowed disabled:opacity-60 disabled:hover:translate-y-0`}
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
                    <TradeDocuments sale needsQuote={needsQuote} order={order} items={items} approve={canApprove} />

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
                                        <table className="w-full border-collapse max-xl:block">
                                            <thead className="bg-canvas max-xl:sr-only">
                                                <tr className="border-b border-divider">
                                                    <th className={thClass}>{t.colItem}</th>
                                                    <th className={thClass}>{t.colQuantity}</th>
                                                    <th className={thClass}>{t.colUnitPrice}</th>
                                                    <th className={thClass}>{t.colLineTotal}</th>
                                                    {isDraft && !fullEditor && (
                                                        <th className={thEndClass}>{t.colActions}</th>
                                                    )}
                                                </tr>
                                            </thead>
                                            <tbody className="max-xl:block">
                                                {items.map((item) => {
                                                    const spec = specs.get(item.id);
                                                    const lineTotal =
                                                        spec?.total ?? Number(item.unit_price) * item.quantity;

                                                    return (
                                                        <tr
                                                            key={item.id}
                                                            className="border-b border-divider last:border-0 max-xl:grid max-xl:grid-cols-3 max-xl:gap-3 max-xl:p-4 max-xl:[&>td]:p-0"
                                                        >
                                                            <td className={`${tdClass} max-xl:col-span-3`}>
                                                                <Link
                                                                    href={`/inventory/${item.inventory_item_id}`}
                                                                    className="font-semibold text-ink transition hover:text-ink"
                                                                >
                                                                    {item.inventory_item?.name ??
                                                                        `#${item.inventory_item_id}`}{' '}
                                                                    · #{item.warehouse_id} {item.tag}
                                                                </Link>
                                                                {order.status === 'draft' && (
                                                                    <PolicyHint
                                                                        customer={order.entity_id}
                                                                        item={item.inventory_item_id}
                                                                    />
                                                                )}
                                                                <p className="mt-0.5 text-xs font-medium text-muted">
                                                                    {spec && (
                                                                        <span className="block">
                                                                            {spec.description} ·{' '}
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
                                                                <span className="mb-1 block text-xs font-medium text-muted xl:hidden">
                                                                    {t.colQuantity}
                                                                </span>
                                                                <span dir="ltr">
                                                                    {formatNumber(item.quantity, locale)}
                                                                </span>
                                                            </td>
                                                            <td className={tdClass}>
                                                                <span className="mb-1 block text-xs font-medium text-muted xl:hidden">
                                                                    {t.colUnitPrice}
                                                                </span>
                                                                <span dir="ltr">
                                                                    {formatAmount(item.unit_price, locale)}
                                                                </span>
                                                            </td>
                                                            <td className={`${tdClass} font-semibold text-ink`}>
                                                                <span className="mb-1 block text-xs font-medium text-muted xl:hidden">
                                                                    {t.colLineTotal}
                                                                </span>
                                                                <span dir="ltr">{formatAmount(lineTotal, locale)}</span>
                                                            </td>
                                                            {isDraft && !fullEditor && (
                                                                <td className={`${tdClass} max-xl:col-span-3`}>
                                                                    <div className="flex items-center justify-end">
                                                                        <DeleteButton
                                                                            action={`/sales/${order.id}/items/${item.id}`}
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
                                            <tfoot className="bg-canvas max-xl:block">
                                                <tr className="border-t border-divider max-xl:flex max-xl:items-center max-xl:justify-between">
                                                    <td
                                                        colSpan={3}
                                                        className="px-4 py-3.5 text-end text-sm font-medium text-muted"
                                                    >
                                                        {t.totalLabel}
                                                    </td>
                                                    <td className={`${tdClass} font-semibold text-ink`}>
                                                        <span dir="ltr">{formatAmount(total, locale)}</span>
                                                    </td>
                                                    {isDraft && !fullEditor && <td className="max-xl:hidden" />}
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
                                        <Link href={`/sales/${order.id}/edit`} className={secondaryButton}>
                                            {locale === 'ar' ? 'إضافة وتعديل البنود' : 'Add or edit lines'}
                                        </Link>
                                    ) : (
                                        <AddItemForm
                                            customer={order.entity_id}
                                            key={order.id}
                                            orderId={order.id}
                                            inventory={inventory}
                                            t={t}
                                        />
                                    )}
                                </>
                            )}
                            {order.status === 'draft' && canApprove && inventory.length > 0 && (
                                <PriceList orderId={order.id} inventory={inventory} />
                            )}
                        </div>

                        <div className="min-w-0 space-y-6">
                            <section className={`${cardClass} p-6`}>
                                <h2 className="text-base font-semibold text-ink">{t.detailsTitle}</h2>
                                <dl className="mt-4 space-y-3 [&_dd]:min-w-0 [&_dd]:text-end [&_dt]:shrink-0">
                                    <div className="flex items-center justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                        <dt className="text-xs font-medium text-muted">{t.orderDateLabel}</dt>
                                        <dd className="text-sm font-semibold text-ink">
                                            {formatDate(order.order_date, locale)}
                                        </dd>
                                    </div>
                                    <div className="flex items-center justify-between gap-3 rounded-md bg-canvas px-4 py-3">
                                        <dt className="text-xs font-medium text-muted">{t.customerLabel}</dt>
                                        <dd className="text-sm font-semibold text-ink">
                                            {order.entity?.name ?? t.notSet}
                                        </dd>
                                    </div>
                                    {order.entity?.email && (
                                        <div className="grid gap-1.5 rounded-md bg-canvas px-4 py-3">
                                            <dt className="text-xs font-medium text-muted">{t.emailLabel}</dt>
                                            <dd className="min-w-0 text-sm font-semibold text-ink">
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
