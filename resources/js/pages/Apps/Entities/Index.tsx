import { Head } from '@inertiajs/react';
import { LinkForModule as Link } from '../../../components/erp/AccessLink';
import { useState } from 'react';

import DeleteButton from '../../../components/erp/DeleteButton';
import EmptyState from '../../../components/erp/EmptyState';
import PageHeader from '../../../components/erp/PageHeader';
import { badgeClass, cardClass, editButtonClass, tdClass, thClass, thEndClass } from '../../../components/erp/styles';
import { BuildingIcon, MailIcon, PencilIcon, PhoneIcon, PlusIcon, SearchIcon } from '../../../components/Icons';
import { primaryButton } from '../../../components/public/buttons';
import StatusBanner from '../../../components/StatusBanner';
import { entityKindLabels, kindLabel } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatNumber } from '../../../lib/format';
import type { Entity } from '../../../types/erp';

interface Props {
    entities: Entity[];
}

const kindTone: Record<string, string> = {
    customer: 'bg-soft text-body',
    supplier: 'bg-amber-50 text-amber-700',
    both: 'bg-soft text-body',
};

const copy = {
    ar: {
        metaTitle: 'الجهات والعملاء',
        eyebrow: 'إدارة العلاقات',
        title: 'الجهات والعملاء',
        description: 'سجل موحد للعملاء والموردين. أضف الجهات وتابع بيانات التواصل والعناوين والملاحظات.',
        backLabel: 'لوحة التحكم',
        addEntity: 'إضافة جهة',
        totalLabel: 'إجمالي الجهات',
        searchLabel: 'ابحث في الجهات',
        searchPlaceholder: 'ابحث بالاسم أو البريد أو الهاتف...',
        emptyTitle: 'لا توجد جهات بعد',
        emptyDescription: 'ابدأ بإضافة أول عميل أو مورد لتظهر بياناته هنا.',
        noResultsTitle: 'لا توجد نتائج مطابقة',
        noResultsDescription: 'جرّب تعديل كلمة البحث أو مسحها لعرض جميع الجهات.',
        clearSearch: 'مسح البحث',
        colName: 'الجهة',
        colKind: 'النوع',
        colContact: 'بيانات التواصل',
        colAddress: 'العنوان',
        colActions: 'الإجراءات',
        edit: 'تعديل',
        delete: 'حذف',
        deleteConfirm: 'هل أنت متأكد من حذف هذه الجهة؟ لا يمكن التراجع عن هذا الإجراء.',
        noContact: 'لا توجد بيانات تواصل',
        noAddress: '—',
    },
    en: {
        metaTitle: 'Entities & Contacts',
        eyebrow: 'Relationships',
        title: 'Entities & Contacts',
        description:
            'One register for customers and suppliers. Add entities and keep track of contact details, addresses and notes.',
        backLabel: 'Dashboard',
        addEntity: 'Add entity',
        totalLabel: 'Total entities',
        searchLabel: 'Search entities',
        searchPlaceholder: 'Search by name, email or phone...',
        emptyTitle: 'No entities yet',
        emptyDescription: 'Start by adding your first customer or supplier and their details will appear here.',
        noResultsTitle: 'No matching results',
        noResultsDescription: 'Try a different search term, or clear it to see every entity.',
        clearSearch: 'Clear search',
        colName: 'Entity',
        colKind: 'Type',
        colContact: 'Contact details',
        colAddress: 'Address',
        colActions: 'Actions',
        edit: 'Edit',
        delete: 'Delete',
        deleteConfirm: 'Are you sure you want to delete this entity? This action cannot be undone.',
        noContact: 'No contact details',
        noAddress: '—',
    },
};

export default function EntitiesIndex({ entities }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const [query, setQuery] = useState('');

    const normalizedQuery = query.trim().toLowerCase();
    const filtered = entities.filter((entity) => {
        if (normalizedQuery === '') {
            return true;
        }

        return [
            entity.name,
            entity.code ?? '',
            entity.tax_number ?? '',
            entity.phone ?? '',
            entity.email ?? '',
            entity.address ?? '',
            entity.notes ?? '',
        ].some((value) => value.toLowerCase().includes(normalizedQuery));
    });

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
                            <Link href="/entities/create" className={primaryButton}>
                                <PlusIcon className="h-4 w-4" />
                                {t.addEntity}
                            </Link>
                        }
                    />

                    {entities.length === 0 ? (
                        <div className="mt-10">
                            <EmptyState
                                icon={<BuildingIcon className="h-6 w-6" />}
                                title={t.emptyTitle}
                                description={t.emptyDescription}
                                action={
                                    <Link href="/entities/create" className={primaryButton}>
                                        <PlusIcon className="h-4 w-4" />
                                        {t.addEntity}
                                    </Link>
                                }
                            />
                        </div>
                    ) : (
                        <>
                            <div className="mt-8 flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
                                <p className="text-sm font-medium text-body">
                                    {t.totalLabel}:{' '}
                                    <span className="text-ink">{formatNumber(entities.length, locale)}</span>
                                </p>

                                <div className="relative w-full sm:w-80">
                                    <label htmlFor="entity-search" className="sr-only">
                                        {t.searchLabel}
                                    </label>
                                    <SearchIcon className="pointer-events-none absolute start-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
                                    <input
                                        id="entity-search"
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
                                        <table className="w-full min-w-[820px] border-collapse">
                                            <thead className="bg-canvas">
                                                <tr className="border-b border-divider">
                                                    <th className={thClass}>{t.colName}</th>
                                                    <th className={thClass}>{t.colKind}</th>
                                                    <th className={thClass}>{t.colContact}</th>
                                                    <th className={thClass}>{t.colAddress}</th>
                                                    <th className={thEndClass}>{t.colActions}</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {filtered.map((entity) => (
                                                    <tr
                                                        key={entity.id}
                                                        className="border-b border-divider transition last:border-0 hover:bg-canvas/70"
                                                    >
                                                        <td className={tdClass}>
                                                            <div className="flex items-center gap-3">
                                                                <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-ink/10 text-ink">
                                                                    <BuildingIcon className="h-5 w-5" />
                                                                </span>
                                                                <div className="min-w-0">
                                                                    <p className="font-semibold text-ink">
                                                                        {entity.name} {entity.code}
                                                                    </p>
                                                                    {entity.notes && (
                                                                        <p className="mt-0.5 max-w-[220px] truncate text-xs text-muted">
                                                                            {entity.notes}
                                                                        </p>
                                                                    )}
                                                                </div>
                                                            </div>
                                                        </td>
                                                        <td className={tdClass}>
                                                            <span
                                                                className={`${badgeClass} ${
                                                                    kindTone[entity.kind] ?? 'bg-soft text-muted'
                                                                }`}
                                                            >
                                                                {kindLabel(entityKindLabels, locale, entity.kind)}
                                                            </span>
                                                        </td>
                                                        <td className={tdClass}>
                                                            {entity.email || entity.phone ? (
                                                                <div className="space-y-1.5">
                                                                    {entity.email && (
                                                                        <p className="flex items-center gap-2 text-xs font-semibold text-ink">
                                                                            <MailIcon className="h-3.5 w-3.5 shrink-0 text-muted" />
                                                                            <span dir="ltr">{entity.email}</span>
                                                                        </p>
                                                                    )}
                                                                    {entity.phone && (
                                                                        <p className="flex items-center gap-2 text-xs font-semibold text-ink">
                                                                            <PhoneIcon className="h-3.5 w-3.5 shrink-0 text-muted" />
                                                                            <span dir="ltr">{entity.phone}</span>
                                                                        </p>
                                                                    )}
                                                                </div>
                                                            ) : (
                                                                <span className="text-xs text-muted">
                                                                    {t.noContact}
                                                                </span>
                                                            )}
                                                        </td>
                                                        <td className={`${tdClass} text-xs font-semibold text-body`}>
                                                            {entity.address || t.noAddress}
                                                        </td>
                                                        <td className={tdClass}>
                                                            <div className="flex items-center justify-end gap-2">
                                                                <Link
                                                                    href={`/entities/${entity.id}/edit`}
                                                                    aria-label={t.edit}
                                                                    title={t.edit}
                                                                    className={editButtonClass}
                                                                >
                                                                    <PencilIcon className="h-4 w-4" />
                                                                </Link>
                                                                <DeleteButton
                                                                    action={`/entities/${entity.id}`}
                                                                    label={t.delete}
                                                                    confirmMessage={t.deleteConfirm}
                                                                />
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
