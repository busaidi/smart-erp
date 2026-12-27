import ValuationTrial from '../../../components/erp/ValuationTrial';
import { Head } from '@inertiajs/react';
import { Warehouses } from '../../../components/erp/StockFields';
import { LinkForModule as Link } from '../../../components/erp/AccessLink';
import { useState } from 'react';

import DeleteButton from '../../../components/erp/DeleteButton';
import EmptyState from '../../../components/erp/EmptyState';
import PageHeader from '../../../components/erp/PageHeader';
import {
    badgeClass,
    cardClass,
    editButtonClass,
    iconButtonClass,
    tdClass,
    thClass,
    thEndClass,
} from '../../../components/erp/styles';
import { EyeIcon, PackageIcon, PencilIcon, PlusIcon, SearchIcon } from '../../../components/Icons';
import { primaryButton } from '../../../components/public/buttons';
import StatusBanner from '../../../components/StatusBanner';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatAmount, formatNumber } from '../../../lib/format';
import type { InventoryItem } from '../../../types/erp';

interface Props {
    items: InventoryItem[];
    available: [number, number][];
    alert_available: boolean;
}

const statusTone: Record<string, string> = {
    in: 'bg-emerald-50 text-emerald-700',
    low: 'bg-amber-50 text-amber-700',
    out: 'bg-red-50 text-red-700',
};

const copy = {
    ar: {
        metaTitle: 'المخزون',
        eyebrow: 'إدارة المخزون',
        title: 'المخزون',
        description: 'تابع الأصناف والكميات وتكلفة الوحدة وحدود إعادة الطلب، وسجّل حركات الإدخال والإخراج لكل صنف.',
        backLabel: 'لوحة التحكم',
        addItem: 'إضافة صنف',
        totalLabel: 'إجمالي الأصناف',
        searchLabel: 'ابحث في المخزون',
        searchPlaceholder: 'ابحث بالاسم أو رمز الصنف...',
        emptyTitle: 'لا توجد أصناف بعد',
        emptyDescription: 'أضف أول صنف ليظهر هنا مع كميته وتكلفته وحالته.',
        noResultsTitle: 'لا توجد نتائج مطابقة',
        noResultsDescription: 'جرّب تعديل كلمة البحث أو مسحها لعرض جميع الأصناف.',
        clearSearch: 'مسح البحث',
        colItem: 'الصنف',
        colUnit: 'الوحدة',
        colQuantity: 'الكمية',
        colCost: 'تكلفة الوحدة',
        colReorder: 'حد إعادة الطلب',
        colStatus: 'الحالة',
        colActions: 'الإجراءات',
        statusIn: 'متوفر',
        statusLow: 'مخزون منخفض',
        statusOut: 'نفد المخزون',
        view: 'عرض التفاصيل',
        edit: 'تعديل',
        delete: 'حذف',
        deleteConfirm: 'حذف هذا الصنف؟ لا يمكن حذف الأصناف المستخدمة أو ذات الرصيد.',
        noSku: 'بدون رمز',
    },
    en: {
        metaTitle: 'Inventory',
        eyebrow: 'Inventory management',
        title: 'Inventory',
        description:
            'Track items, quantities, unit cost and reorder levels, and record stock-in and stock-out movements for every item.',
        backLabel: 'Dashboard',
        addItem: 'Add item',
        totalLabel: 'Total items',
        searchLabel: 'Search inventory',
        searchPlaceholder: 'Search by name or SKU...',
        emptyTitle: 'No items yet',
        emptyDescription: 'Add your first item and its quantity, cost and status will appear here.',
        noResultsTitle: 'No matching results',
        noResultsDescription: 'Try a different search term, or clear it to see every item.',
        clearSearch: 'Clear search',
        colItem: 'Item',
        colUnit: 'Unit',
        colQuantity: 'Quantity',
        colCost: 'Unit cost',
        colReorder: 'Reorder level',
        colStatus: 'Status',
        colActions: 'Actions',
        statusIn: 'In stock',
        statusLow: 'Low stock',
        statusOut: 'Out of stock',
        view: 'View details',
        edit: 'Edit',
        delete: 'Delete',
        deleteConfirm: 'Delete this item? Only unused items with zero stock can be deleted.',
        noSku: 'No SKU',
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

export default function InventoryIndex({ items, available, alert_available }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const free = new Map(available);
    const [query, setQuery] = useState('');

    const normalizedQuery = query.trim().toLowerCase();
    const filtered = items.filter((item) => {
        if (normalizedQuery === '') {
            return true;
        }

        return [item.name, item.sku ?? '', item.unit, item.category ?? '', item.barcode ?? ''].some((value) =>
            value.toLowerCase().includes(normalizedQuery),
        );
    });

    const statusLabel = (status: 'in' | 'low' | 'out') => {
        if (status === 'out') {
            return t.statusOut;
        }

        return status === 'low' ? t.statusLow : t.statusIn;
    };

    return (
        <>
            <Head title={t.metaTitle} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />
                    {alert_available && (
                        <p className="mb-3 text-sm text-muted">
                            {locale === 'ar'
                                ? 'حالة إعادة الطلب حسب المتاح بعد خصم المحجوز والمنتهي والكميات في الطريق.'
                                : 'Reorder status uses available quantities excluding reservations, expired stock and transfers in transit.'}
                        </p>
                    )}
                    <PageHeader
                        backHref="/dashboard"
                        backLabel={t.backLabel}
                        eyebrow={t.eyebrow}
                        title={t.title}
                        description={t.description}
                        action={
                            <Link href="/inventory/create" className={primaryButton}>
                                <PlusIcon className="h-4 w-4" />
                                {t.addItem}
                            </Link>
                        }
                    />
                    <Warehouses />
                    <ValuationTrial />

                    {items.length === 0 ? (
                        <div className="mt-10">
                            <EmptyState
                                icon={<PackageIcon className="h-6 w-6" />}
                                title={t.emptyTitle}
                                description={t.emptyDescription}
                                action={
                                    <Link href="/inventory/create" className={primaryButton}>
                                        <PlusIcon className="h-4 w-4" />
                                        {t.addItem}
                                    </Link>
                                }
                            />
                        </div>
                    ) : (
                        <>
                            <div className="mt-8 flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
                                <p className="text-sm font-medium text-body">
                                    {t.totalLabel}:{' '}
                                    <span className="text-ink">{formatNumber(items.length, locale)}</span>
                                </p>

                                <div className="relative w-full sm:w-80">
                                    <label htmlFor="inventory-search" className="sr-only">
                                        {t.searchLabel}
                                    </label>
                                    <SearchIcon className="pointer-events-none absolute start-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
                                    <input
                                        id="inventory-search"
                                        type="search"
                                        value={query}
                                        onChange={(event) => setQuery(event.target.value)}
                                        placeholder={t.searchPlaceholder}
                                        className="w-full rounded-sm border border-line bg-surface py-2.5 ps-11 pe-4 text-sm text-ink outline-none transition placeholder:text-muted focus:border-ink focus:ring-2 focus:ring-ink/10"
                                    />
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
                                        onClick={() => setQuery('')}
                                        className="mt-5 inline-flex items-center gap-2 rounded-sm border border-line bg-surface px-4 py-2.5 text-sm font-medium text-ink transition hover:border-ink hover:bg-soft"
                                    >
                                        {t.clearSearch}
                                    </button>
                                </div>
                            ) : (
                                <div className={`${cardClass} mt-5 overflow-hidden`}>
                                    <div className="overflow-x-auto">
                                        <table className="w-full min-w-[860px] border-collapse">
                                            <thead className="bg-canvas">
                                                <tr className="border-b border-divider">
                                                    <th className={thClass}>{t.colItem}</th>
                                                    <th className={thClass}>{t.colUnit}</th>
                                                    <th className={thClass}>{t.colQuantity}</th>
                                                    <th className={thClass}>{t.colCost}</th>
                                                    <th className={thClass}>{t.colReorder}</th>
                                                    <th className={thClass}>{t.colStatus}</th>
                                                    <th className={thEndClass}>{t.colActions}</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {filtered.map((item) => {
                                                    const status = stockStatus(
                                                        alert_available
                                                            ? {
                                                                  ...item,
                                                                  quantity: free.get(item.id) ?? 0,
                                                              }
                                                            : item,
                                                    );

                                                    return (
                                                        <tr
                                                            key={item.id}
                                                            className="border-b border-divider transition last:border-0 hover:bg-canvas/70"
                                                        >
                                                            <td className={tdClass}>
                                                                <div className="flex items-center gap-3">
                                                                    <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-soft text-body">
                                                                        <PackageIcon className="h-5 w-5" />
                                                                    </span>
                                                                    <div className="min-w-0">
                                                                        <Link
                                                                            href={`/inventory/${item.id}`}
                                                                            className="font-semibold text-ink transition hover:text-ink"
                                                                        >
                                                                            {item.name}
                                                                        </Link>
                                                                        <p className="mt-0.5 text-xs font-medium text-muted">
                                                                            {item.sku ? (
                                                                                <span dir="ltr">{item.sku}</span>
                                                                            ) : (
                                                                                t.noSku
                                                                            )}
                                                                        </p>
                                                                    </div>
                                                                </div>
                                                            </td>
                                                            <td className={`${tdClass} font-semibold`}>{item.unit}</td>
                                                            <td className={`${tdClass} font-semibold text-ink`}>
                                                                <span dir="ltr">
                                                                    {formatNumber(item.quantity, locale)}
                                                                </span>
                                                            </td>
                                                            <td className={tdClass}>
                                                                <span dir="ltr">
                                                                    {formatAmount(item.unit_cost, locale)}
                                                                </span>
                                                            </td>
                                                            <td className={tdClass}>
                                                                <span dir="ltr">
                                                                    {formatNumber(item.reorder_level, locale)}
                                                                </span>
                                                            </td>
                                                            <td className={tdClass}>
                                                                <span className={`${badgeClass} ${statusTone[status]}`}>
                                                                    {statusLabel(status)}
                                                                </span>
                                                            </td>
                                                            <td className={tdClass}>
                                                                <div className="flex items-center justify-end gap-2">
                                                                    <Link
                                                                        href={`/inventory/${item.id}`}
                                                                        aria-label={t.view}
                                                                        title={t.view}
                                                                        className={iconButtonClass}
                                                                    >
                                                                        <EyeIcon className="h-4 w-4" />
                                                                    </Link>
                                                                    <Link
                                                                        href={`/inventory/${item.id}/edit`}
                                                                        aria-label={t.edit}
                                                                        title={t.edit}
                                                                        className={editButtonClass}
                                                                    >
                                                                        <PencilIcon className="h-4 w-4" />
                                                                    </Link>
                                                                    <DeleteButton
                                                                        action={`/inventory/${item.id}`}
                                                                        label={t.delete}
                                                                        confirmMessage={t.deleteConfirm}
                                                                    />
                                                                </div>
                                                            </td>
                                                        </tr>
                                                    );
                                                })}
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
