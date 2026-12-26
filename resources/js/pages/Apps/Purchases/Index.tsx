import { Head } from '@inertiajs/react';
import { LinkForModule as Link } from '../../../components/erp/AccessLink';
import { useState } from 'react';

import DeleteButton from '../../../components/erp/DeleteButton';
import EmptyState from '../../../components/erp/EmptyState';
import PageHeader from '../../../components/erp/PageHeader';
import StatCard, { StatGrid } from '../../../components/erp/StatCard';
import {
    badgeClass,
    cardClass,
    editButtonClass,
    fieldClass,
    iconButtonClass,
    tdClass,
    thClass,
    thEndClass,
} from '../../../components/erp/styles';
import {
    ChartIcon,
    CheckIcon,
    ClockIcon,
    EyeIcon,
    PencilIcon,
    PlusIcon,
    SearchIcon,
    TruckIcon,
} from '../../../components/Icons';
import { primaryButton } from '../../../components/public/buttons';
import StatusBanner from '../../../components/StatusBanner';
import { kindLabel, purchaseStatusLabels } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatAmount, formatDate, formatNumber } from '../../../lib/format';
import type { PurchaseOrderStatus, PurchaseOrderSummary } from '../../../types/erp';

interface Props {
    orders: PurchaseOrderSummary[];
}

const statuses: PurchaseOrderStatus[] = ['draft', 'ordered', 'received', 'cancelled'];

const statusTone: Record<string, string> = {
    draft: 'bg-soft text-body',
    ordered: 'bg-soft text-body',
    received: 'bg-emerald-50 text-emerald-700',
    cancelled: 'bg-red-50 text-red-700',
};

const copy = {
    ar: {
        metaTitle: 'المشتريات',
        eyebrow: 'دورة الشراء',
        title: 'المشتريات',
        description:
            'أدر أوامر الشراء من الموردين: أنشئ الطلب، أضف البنود، اعتمده ثم استلمه لإضافة الكميات إلى المخزون تلقائياً.',
        backLabel: 'لوحة التحكم',
        addOrder: 'أمر شراء جديد',
        statTotal: 'إجمالي الأوامر',
        statOpen: 'أوامر مفتوحة',
        statOpenHint: 'مسودة أو معتمدة',
        statReceived: 'أوامر مستلمة',
        statReceivedHint: 'أُضيفت إلى المخزون',
        statValue: 'قيمة الأوامر',
        statValueHint: 'بدون الأوامر الملغاة',
        searchLabel: 'ابحث في أوامر الشراء',
        searchPlaceholder: 'ابحث برقم الطلب أو اسم المورد...',
        filterLabel: 'تصفية حسب الحالة',
        allStatuses: 'جميع الحالات',
        emptyTitle: 'لا توجد أوامر شراء بعد',
        emptyDescription: 'ابدأ بإنشاء أول أمر شراء من مورد وأضف إليه البنود ثم اعتمده واستلمه.',
        noResultsTitle: 'لا توجد نتائج مطابقة',
        noResultsDescription: 'جرّب تعديل كلمة البحث أو تغيير عامل التصفية.',
        clearFilters: 'مسح البحث والتصفية',
        colOrder: 'رقم الطلب',
        colSupplier: 'المورد',
        colStatus: 'الحالة',
        colItems: 'البنود',
        colTotal: 'الإجمالي',
        colActions: 'الإجراءات',
        itemsUnit: 'بند',
        quantityShort: 'الكمية',
        view: 'عرض التفاصيل',
        edit: 'تعديل',
        delete: 'حذف',
        deleteConfirm: 'هل أنت متأكد من حذف أمر الشراء هذا؟ سيتم حذف بنوده أيضاً.',
        noSupplier: 'مورد غير محدد',
        noContact: 'لا توجد بيانات تواصل',
    },
    en: {
        metaTitle: 'Purchases',
        eyebrow: 'Purchasing cycle',
        title: 'Purchases',
        description:
            'Manage supplier purchase orders: create an order, add line items, mark it as ordered, then receive it to add quantities to stock automatically.',
        backLabel: 'Dashboard',
        addOrder: 'New purchase order',
        statTotal: 'Total orders',
        statOpen: 'Open orders',
        statOpenHint: 'Draft or ordered',
        statReceived: 'Received orders',
        statReceivedHint: 'Added to stock',
        statValue: 'Orders value',
        statValueHint: 'Excluding cancelled orders',
        searchLabel: 'Search purchase orders',
        searchPlaceholder: 'Search by order number or supplier name...',
        filterLabel: 'Filter by status',
        allStatuses: 'All statuses',
        emptyTitle: 'No purchase orders yet',
        emptyDescription:
            'Start by creating your first purchase order from a supplier, add line items, then mark it as ordered and receive it.',
        noResultsTitle: 'No matching results',
        noResultsDescription: 'Try a different search term or change the status filter.',
        clearFilters: 'Clear search and filter',
        colOrder: 'Order number',
        colSupplier: 'Supplier',
        colStatus: 'Status',
        colItems: 'Items',
        colTotal: 'Total',
        colActions: 'Actions',
        itemsUnit: 'items',
        quantityShort: 'Qty',
        view: 'View details',
        edit: 'Edit',
        delete: 'Delete',
        deleteConfirm: 'Are you sure you want to delete this purchase order? Its line items will be deleted too.',
        noSupplier: 'Unassigned supplier',
        noContact: 'No contact details',
    },
};

export default function PurchasesIndex({ orders }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const [query, setQuery] = useState('');
    const [statusFilter, setStatusFilter] = useState<'all' | PurchaseOrderStatus>('all');

    const normalizedQuery = query.trim().toLowerCase();
    const filtered = orders.filter((order) => {
        if (statusFilter !== 'all' && order.status !== statusFilter) {
            return false;
        }

        if (normalizedQuery === '') {
            return true;
        }

        const haystack = [
            order.order_number,
            order.entity?.name ?? '',
            order.notes ?? '',
            purchaseStatusLabels.ar[order.status] ?? '',
            purchaseStatusLabels.en[order.status] ?? '',
        ];

        return haystack.some((value) => value.toLowerCase().includes(normalizedQuery));
    });

    const openOrders = orders.filter((order) => order.status === 'draft' || order.status === 'ordered').length;
    const receivedOrders = orders.filter((order) => order.status === 'received').length;
    const activeValue = orders
        .filter((order) => order.status !== 'cancelled')
        .reduce((sum, order) => sum + Number(order.total), 0);

    return (
        <>
            <Head title={t.metaTitle} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />

                    <PageHeader
                        backHref="/dashboard"
                        backLabel={t.backLabel}
                        eyebrow={t.eyebrow}
                        title={t.title}
                        description={t.description}
                        action={
                            <Link href="/purchases/create" className={primaryButton}>
                                <PlusIcon className="h-4 w-4" />
                                {t.addOrder}
                            </Link>
                        }
                    />

                    {orders.length === 0 ? (
                        <div className="mt-10">
                            <EmptyState
                                icon={<TruckIcon className="h-6 w-6" />}
                                title={t.emptyTitle}
                                description={t.emptyDescription}
                                action={
                                    <Link href="/purchases/create" className={primaryButton}>
                                        <PlusIcon className="h-4 w-4" />
                                        {t.addOrder}
                                    </Link>
                                }
                            />
                        </div>
                    ) : (
                        <>
                            <div className="mt-6">
                                <StatGrid>
                                    <StatCard
                                        label={t.statTotal}
                                        value={<span dir="ltr">{formatNumber(orders.length, locale)}</span>}
                                        icon={<TruckIcon className="h-5 w-5" />}
                                        tone="amber"
                                    />
                                    <StatCard
                                        label={t.statOpen}
                                        value={<span dir="ltr">{formatNumber(openOrders, locale)}</span>}
                                        hint={t.statOpenHint}
                                        icon={<ClockIcon className="h-5 w-5" />}
                                        tone="sky"
                                    />
                                    <StatCard
                                        label={t.statReceived}
                                        value={<span dir="ltr">{formatNumber(receivedOrders, locale)}</span>}
                                        hint={t.statReceivedHint}
                                        icon={<CheckIcon className="h-5 w-5" />}
                                        tone="emerald"
                                    />
                                    <StatCard
                                        label={t.statValue}
                                        value={<span dir="ltr">{formatAmount(activeValue, locale)}</span>}
                                        hint={t.statValueHint}
                                        icon={<ChartIcon className="h-5 w-5" />}
                                        tone="violet"
                                    />
                                </StatGrid>
                            </div>

                            <div className="mt-8 flex flex-col gap-4 lg:flex-row lg:items-center lg:justify-between">
                                <div className="relative w-full lg:w-96">
                                    <label htmlFor="purchases-search" className="sr-only">
                                        {t.searchLabel}
                                    </label>
                                    <SearchIcon className="pointer-events-none absolute start-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
                                    <input
                                        id="purchases-search"
                                        type="search"
                                        value={query}
                                        onChange={(event) => setQuery(event.target.value)}
                                        placeholder={t.searchPlaceholder}
                                        className={`${fieldClass} ps-11`}
                                    />
                                </div>

                                <div className="w-full sm:w-56">
                                    <label htmlFor="purchases-status-filter" className="sr-only">
                                        {t.filterLabel}
                                    </label>
                                    <select
                                        id="purchases-status-filter"
                                        value={statusFilter}
                                        onChange={(event) =>
                                            setStatusFilter(event.target.value as 'all' | PurchaseOrderStatus)
                                        }
                                        className={fieldClass}
                                    >
                                        <option value="all">{t.allStatuses}</option>
                                        {statuses.map((status) => (
                                            <option key={status} value={status}>
                                                {kindLabel(purchaseStatusLabels, locale, status)}
                                            </option>
                                        ))}
                                    </select>
                                </div>
                            </div>

                            {filtered.length === 0 ? (
                                <div className={`${cardClass} mt-5 flex flex-col items-center px-6 py-12 text-center`}>
                                    <span className="flex h-14 w-14 items-center justify-center rounded-lg bg-soft text-muted">
                                        <SearchIcon className="h-6 w-6" />
                                    </span>
                                    <h2 className="mt-4 text-base font-semibold text-ink">{t.noResultsTitle}</h2>
                                    <p className="mt-1.5 max-w-sm text-sm leading-7 text-muted">
                                        {t.noResultsDescription}
                                    </p>
                                    <button
                                        type="button"
                                        onClick={() => {
                                            setQuery('');
                                            setStatusFilter('all');
                                        }}
                                        className="mt-5 inline-flex items-center gap-2 rounded-sm border border-line bg-surface px-4 py-2.5 text-sm font-medium text-ink transition hover:border-ink hover:bg-soft"
                                    >
                                        {t.clearFilters}
                                    </button>
                                </div>
                            ) : (
                                <div className={`${cardClass} mt-5 overflow-hidden`}>
                                    <div className="overflow-x-auto">
                                        <table className="w-full min-w-[960px] border-collapse">
                                            <thead className="bg-canvas">
                                                <tr className="border-b border-divider">
                                                    <th className={thClass}>{t.colOrder}</th>
                                                    <th className={thClass}>{t.colSupplier}</th>
                                                    <th className={thClass}>{t.colStatus}</th>
                                                    <th className={thClass}>{t.colItems}</th>
                                                    <th className={thClass}>{t.colTotal}</th>
                                                    <th className={thEndClass}>{t.colActions}</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {filtered.map((order) => (
                                                    <tr
                                                        key={order.id}
                                                        className="border-b border-divider transition last:border-0 hover:bg-canvas/70"
                                                    >
                                                        <td className={tdClass}>
                                                            <Link
                                                                href={`/purchases/${order.id}`}
                                                                className="font-semibold text-ink transition hover:text-ink"
                                                            >
                                                                <span dir="ltr">{order.order_number}</span>
                                                            </Link>
                                                            <p className="mt-0.5 text-xs font-medium text-muted">
                                                                {formatDate(order.order_date, locale)}
                                                            </p>
                                                        </td>
                                                        <td className={tdClass}>
                                                            <p className="font-medium text-ink">
                                                                {order.entity?.name ?? t.noSupplier}
                                                            </p>
                                                            <p className="mt-0.5 text-xs font-medium text-muted">
                                                                {order.entity?.email ? (
                                                                    <span dir="ltr">{order.entity.email}</span>
                                                                ) : order.entity?.phone ? (
                                                                    <span dir="ltr">{order.entity.phone}</span>
                                                                ) : (
                                                                    t.noContact
                                                                )}
                                                            </p>
                                                        </td>
                                                        <td className={tdClass}>
                                                            <span
                                                                className={`${badgeClass} ${
                                                                    statusTone[order.status] ?? 'bg-soft text-body'
                                                                }`}
                                                            >
                                                                {kindLabel(purchaseStatusLabels, locale, order.status)}
                                                            </span>
                                                        </td>
                                                        <td className={tdClass}>
                                                            <span className="font-semibold text-ink">
                                                                <span dir="ltr">
                                                                    {formatNumber(order.items_count, locale)}
                                                                </span>{' '}
                                                                {t.itemsUnit}
                                                            </span>
                                                            {order.total_quantity > 0 && (
                                                                <p className="mt-0.5 text-xs font-medium text-muted">
                                                                    {t.quantityShort}:{' '}
                                                                    <span dir="ltr">
                                                                        {formatNumber(order.total_quantity, locale)}
                                                                    </span>
                                                                </p>
                                                            )}
                                                        </td>
                                                        <td className={`${tdClass} font-semibold text-ink`}>
                                                            <span dir="ltr">{formatAmount(order.total, locale)}</span>
                                                        </td>
                                                        <td className={tdClass}>
                                                            <div className="flex items-center justify-end gap-2">
                                                                <Link
                                                                    href={`/purchases/${order.id}`}
                                                                    aria-label={t.view}
                                                                    title={t.view}
                                                                    className={iconButtonClass}
                                                                >
                                                                    <EyeIcon className="h-4 w-4" />
                                                                </Link>
                                                                {order.status === 'draft' && (
                                                                    <Link
                                                                        href={`/purchases/${order.id}/edit`}
                                                                        aria-label={t.edit}
                                                                        title={t.edit}
                                                                        className={editButtonClass}
                                                                    >
                                                                        <PencilIcon className="h-4 w-4" />
                                                                    </Link>
                                                                )}
                                                                {(order.status === 'draft' ||
                                                                    order.status === 'cancelled') && (
                                                                    <DeleteButton
                                                                        action={`/purchases/${order.id}`}
                                                                        label={t.delete}
                                                                        confirmMessage={t.deleteConfirm}
                                                                    />
                                                                )}
                                                            </div>
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                </div>
                            )}
                        </>
                    )}
                </section>
            </PublicLayout>
        </>
    );
}
