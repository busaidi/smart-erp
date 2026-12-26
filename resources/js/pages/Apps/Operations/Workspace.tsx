import { Form, Head, usePage } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';
import PageHeader from '../../../components/erp/PageHeader';
import StatCard, { StatGrid } from '../../../components/erp/StatCard';
import { cardClass, fieldClass } from '../../../components/erp/styles';
import { PlusIcon, SearchIcon } from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import StatusBanner from '../../../components/StatusBanner';
import { useLocale } from '../../../i18n';
import { formatOmr } from '../../../lib/format';
import PublicLayout from '../../../layouts/PublicLayout';
import type { SharedProps } from '../../../types';

export type Module = 'pos' | 'crm' | 'projects' | 'manufacturing' | 'assets' | 'currencies';
type Field = {
    name: string;
    label: string;
    type?: 'number' | 'date';
    maxLength?: number;
    min?: number;
    max?: number;
    step?: string;
    defaultValue?: string;
    placeholder?: string;
};
export const text = (name: string, label: string, maxLength = 120): Field => ({ name, label, maxLength });
export const amount = (name: string, label: string, min = 0): Field => ({
    name,
    label,
    type: 'number',
    step: '0.001',
    min,
    max: 999999999999.999,
});
export const units = (name: string, label: string, min = 1, max = 1000000000): Field => ({
    name,
    label,
    type: 'number',
    min,
    max,
    step: '1',
});
export const date = (name: string, label: string, defaultValue: string): Field => ({
    name,
    label,
    type: 'date',
    defaultValue,
});

export function useLabels() {
    const locale = useLocale();
    const t = (ar: string, en: string) => (locale === 'ar' ? ar : en);
    const money = (value: string) => (
        <bdi>
            {formatOmr(value, locale)} {t('ر.ع.', 'OMR')}
        </bdi>
    );
    return { locale, t, money };
}

interface EditorProps {
    path: Module;
    submit: string;
    fields?: Field[];
    values?: Record<string, string | number>;
    onSaved?: () => void;
}
export function Editor({ path, submit, fields = [], values, onSaved }: EditorProps) {
    const { t } = useLabels();
    return (
        <Form
            action={'/' + path}
            method={values ? 'put' : 'post'}
            options={{ preserveScroll: true }}
            resetOnSuccess
            onSuccess={onSaved}
            className={fields.length ? 'min-w-0 grow' : 'min-w-0'}
        >
            {({ errors, processing }) => (
                <>
                    {Object.entries(values ?? {}).map(([key, value]) => (
                        <input type="hidden" name={key} key={key} value={value} />
                    ))}
                    <div className="flex flex-wrap items-end gap-3">
                        {fields.map(({ name, label, ...props }) => (
                            <label key={name} className="grid min-w-0 grow basis-44 gap-2 text-sm font-medium">
                                {label}
                                <input
                                    name={name}
                                    required
                                    {...props}
                                    dir={props.type ? 'ltr' : 'auto'}
                                    className={fieldClass}
                                    aria-invalid={!!errors[name]}
                                />
                            </label>
                        ))}
                        <button
                            disabled={processing}
                            className={(fields.length ? primaryButton : secondaryButton) + ' disabled:opacity-50'}
                        >
                            {processing ? t('جارٍ الحفظ…', 'Saving…') : submit}
                        </button>
                    </div>
                    {Object.keys(errors).length > 0 && (
                        <p role="alert" className="mt-2 text-sm text-red-600">
                            {Object.values(errors).join(' · ')}
                        </p>
                    )}
                </>
            )}
        </Form>
    );
}

export function RecordCard({
    title,
    tag,
    details,
    children,
}: {
    title: string;
    tag: string;
    details: [string, ReactNode][];
    children?: ReactNode;
}) {
    return (
        <article className={cardClass + ' space-y-4 p-4 wrap-anywhere sm:p-6'}>
            <div className="flex flex-wrap items-center justify-between gap-3">
                <h2 className="text-lg font-semibold text-ink">
                    <bdi>{title}</bdi>
                </h2>
                <span className="rounded-sm bg-soft px-3 py-1 text-xs font-medium text-body">{tag}</span>
            </div>
            <dl className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4">
                {details.map(([label, value]) => (
                    <div key={label}>
                        <dt className="text-xs text-muted">{label}</dt>
                        <dd className="mt-1 text-sm font-medium text-ink tabular-nums">{value}</dd>
                    </div>
                ))}
            </dl>
            {children}
        </article>
    );
}
export function Actions({ children }: { children: ReactNode }) {
    return <div className="flex flex-wrap items-end gap-3 border-t border-divider pt-4">{children}</div>;
}

interface WorkspaceProps<T> {
    path: Module;
    rows: T[];
    title: string;
    description: string;
    create: string;
    fields: Field[];
    stats: [string, ReactNode][];
    search: (row: T) => string;
    children: (row: T, edit: boolean) => ReactNode;
}
export function Workspace<T extends { id: number }>({
    path,
    rows,
    title,
    description,
    create,
    fields,
    stats,
    search,
    children,
}: WorkspaceProps<T>) {
    const { t } = useLabels();
    const { permissions } = usePage<SharedProps>().props;
    const canCreate = permissions.includes(path + '.create');
    const canEdit = permissions.includes(path + '.update');
    const [open, setOpen] = useState(rows.length === 0);
    const [query, setQuery] = useState('');
    const visible = rows.filter((row) => search(row).toLowerCase().includes(query.trim().toLowerCase()));
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <section className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader
                    title={title}
                    description={description}
                    backHref="/dashboard"
                    backLabel={t('لوحة التحكم', 'Dashboard')}
                    action={
                        canCreate && (
                            <button className={primaryButton} aria-expanded={open} onClick={() => setOpen(!open)}>
                                {!open && <PlusIcon className="size-4" />}
                                {open ? t('إخفاء النموذج', 'Hide form') : create}
                            </button>
                        )
                    }
                />
                <StatusBanner />
                <StatGrid>
                    {stats.map(([label, value]) => (
                        <StatCard key={label} label={label} value={value} />
                    ))}
                </StatGrid>
                {canCreate && open && (
                    <section className={cardClass + ' space-y-4 p-4 sm:p-6'}>
                        <h2 className="font-semibold text-ink">{create}</h2>
                        <Editor
                            path={path}
                            fields={fields}
                            submit={create}
                            onSaved={() => {
                                setQuery('');
                                setOpen(false);
                            }}
                        />
                    </section>
                )}
                {rows.length > 0 && (
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <h2 className="font-semibold text-ink">
                            {t('السجلات', 'Records')} <span className="text-sm text-muted">({visible.length})</span>
                        </h2>
                        <label className="relative w-full sm:w-72">
                            <SearchIcon className="pointer-events-none absolute start-3 top-3 size-4 text-muted" />
                            <input
                                type="search"
                                aria-label={t('بحث في السجلات', 'Search records')}
                                placeholder={t('بحث في السجلات', 'Search records')}
                                value={query}
                                onChange={(e) => setQuery(e.target.value)}
                                className={fieldClass + ' ps-10'}
                            />
                        </label>
                    </div>
                )}
                {visible.length === 0 && (
                    <p className={cardClass + ' p-8 text-center text-sm text-muted'}>
                        {rows.length
                            ? t('لا توجد نتائج مطابقة', 'No matching records')
                            : t('لا توجد سجلات حتى الآن.', 'No records yet.')}
                    </p>
                )}
                <div className="grid gap-4">
                    {visible.map((row) => (
                        <div key={row.id} className="min-w-0">
                            {children(row, canEdit)}
                        </div>
                    ))}
                </div>
            </section>
        </PublicLayout>
    );
}
