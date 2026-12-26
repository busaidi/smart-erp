import { Head, usePage } from '@inertiajs/react';
import { LinkForModule as Link } from '../../../components/erp/AccessLink';

import DeleteButton from '../../../components/erp/DeleteButton';
import PageHeader from '../../../components/erp/PageHeader';
import StatCard, { StatGrid } from '../../../components/erp/StatCard';
import { badgeClass, cardClass, editButtonClass, tdClass, thClass, thEndClass } from '../../../components/erp/styles';
import {
    CalculatorIcon,
    ChartIcon,
    FileChartIcon,
    LayoutGridIcon,
    PencilIcon,
    PlusIcon,
    TargetIcon,
} from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import StatusBanner from '../../../components/StatusBanner';
import { accountDisplayName, accountKindLabels, kindLabel } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatOmr as formatAmount, journalNumber, formatDate, formatNumber } from '../../../lib/format';
import type { AccountEntry, AccountWithBalance, AccountingSummary } from '../../../types/erp';

interface Props {
    page: number;
    pages: number;
    accounts: AccountWithBalance[];
    entries: AccountEntry[];
    summary: AccountingSummary;
}

const accountKindTone: Record<string, string> = {
    asset: 'bg-soft text-body',
    liability: 'bg-amber-50 text-amber-700',
    equity: 'bg-soft text-body',
    revenue: 'bg-emerald-50 text-emerald-700',
    expense: 'bg-soft text-body',
};

const copy = {
    ar: {
        metaTitle: 'المحاسبة',
        eyebrow: 'الإدارة المالية',
        title: 'المحاسبة',
        description: 'شجرة الحسابات وقيود اليومية مع أرصدة فورية لكل حساب.',
        backLabel: 'لوحة التحكم',
        addAccount: 'إضافة حساب',
        recordEntry: 'قيد يومية جديد',
        totalDebit: 'إجمالي المدين',
        totalCredit: 'إجمالي الدائن',
        netBalance: 'فرق الترحيل',
        totalEntries: 'قيود يومية',
        accountsCountHint: 'الحسابات',
        accountsTitle: 'شجرة الحسابات',
        accountsSubtitle: 'جميع الحسابات المحاسبية وأرصدتها الحالية',
        accountsCountLabel: 'حساب',
        colCode: 'الرمز',
        colName: 'اسم الحساب',
        colKind: 'النوع',
        colBalance: 'الرصيد',
        colActions: 'الإجراءات',
        noAccountsTitle: 'لا توجد حسابات بعد',
        noAccountsText: 'ابدأ بإنشاء أول حساب في شجرة الحسابات لتسجيل القيود عليه.',
        editAccount: 'تعديل الحساب',
        deleteAccount: 'حذف الحساب',
        deleteAccountConfirm: 'هل أنت متأكد من حذف هذا الحساب؟',
        entriesTitle: 'قيود يومية',
        entriesSubtitle: 'أحدث القيود المسجلة في دفتر اليومية',
        entriesCountLabel: 'قيد',
        colDate: 'التاريخ',
        number: 'رقم القيد',
        status: 'الحالة',
        posted: 'مرحّل',
        draft: 'مسودة',
        view: 'عرض',
        financial: 'التقارير المالية',
        colDescription: 'الوصف',
        colAmount: 'المبلغ',
        noEntriesTitle: 'لا توجد قيود يومية بعد',
        noEntriesText: 'أنشئ مسودة قيد يومية وراجعها ثم رحّلها لتحديث الأرصدة.',
    },
    en: {
        metaTitle: 'Accounting',
        eyebrow: 'Finance',
        title: 'Accounting',
        description: 'Chart of accounts, debit and credit entries, and live balances for every account.',
        backLabel: 'Dashboard',
        addAccount: 'Add account',
        recordEntry: 'New journal entry',
        totalDebit: 'Total debit',
        totalCredit: 'Total credit',
        netBalance: 'Posting difference',
        totalEntries: 'Journal entries',
        accountsCountHint: 'Accounts',
        accountsTitle: 'Chart of Accounts',
        accountsSubtitle: 'All accounting accounts and their current balances',
        accountsCountLabel: 'accounts',
        colCode: 'Code',
        colName: 'Account name',
        colKind: 'Type',
        colBalance: 'Balance',
        colActions: 'Actions',
        noAccountsTitle: 'No accounts yet',
        noAccountsText: 'Start by creating your first account so you can post entries to it.',
        editAccount: 'Edit account',
        deleteAccount: 'Delete account',
        deleteAccountConfirm: 'Are you sure you want to delete this account?',
        entriesTitle: 'Journal Entries',
        entriesSubtitle: 'The latest entries recorded in the journal',
        entriesCountLabel: 'entries',
        colDate: 'Date',
        number: 'Journal no.',
        status: 'Status',
        posted: 'Posted',
        draft: 'Draft',
        view: 'View',
        financial: 'Financial reports',
        colDescription: 'Description',
        colAmount: 'Amount',
        noEntriesTitle: 'No journal entries yet',
        noEntriesText: 'Create a draft, review it and post it to update account balances.',
    },
};

export default function AccountingIndex({ accounts, entries, summary, page, pages }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const { errors } = usePage().props;
    const netBalance = Number(summary.balance);
    const accountsById = new Map(accounts.map((account) => [account.id, account]));
    const depthOf = (account: AccountWithBalance) => {
        let depth = 0;
        let parentId = account.parent_id;
        const seen = new Set<number>();

        while (parentId !== null && !seen.has(parentId)) {
            seen.add(parentId);
            parentId = accountsById.get(parentId)?.parent_id ?? null;
            depth += 1;
        }

        return depth;
    };

    return (
        <>
            <Head title={t.metaTitle} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />
                    {errors.account && (
                        <p role="alert" className="text-red-700">
                            {errors.account}
                        </p>
                    )}

                    <PageHeader
                        backHref="/dashboard"
                        backLabel={t.backLabel}
                        eyebrow={t.eyebrow}
                        title={t.title}
                        description={t.description}
                        action={
                            <>
                                <Link className={secondaryButton} href="/accounting/taxes">
                                    {locale === 'ar' ? 'الضرائب' : 'Taxes'}
                                </Link>
                                <Link className={secondaryButton} href="/accounting/treasury">
                                    {locale === 'ar' ? 'الذمم والخزينة' : 'Balances and treasury'}
                                </Link>
                                <Link className={secondaryButton} href="/reports/financial">
                                    {t.financial}
                                </Link>
                                <Link href="/accounting/accounts/create" className={secondaryButton}>
                                    <PlusIcon className="h-4 w-4" />
                                    {t.addAccount}
                                </Link>
                                <Link href="/accounting/entries/create" className={primaryButton}>
                                    <PlusIcon className="h-4 w-4" />
                                    {t.recordEntry}
                                </Link>
                            </>
                        }
                    />

                    <div className="mt-6">
                        <StatGrid>
                            <StatCard
                                label={t.totalDebit}
                                value={<span dir="ltr">{formatAmount(summary.total_debit, locale)}</span>}
                                icon={<ChartIcon className="h-5 w-5" />}
                                tone="sky"
                            />
                            <StatCard
                                label={t.totalCredit}
                                value={<span dir="ltr">{formatAmount(summary.total_credit, locale)}</span>}
                                icon={<CalculatorIcon className="h-5 w-5" />}
                                tone="violet"
                            />
                            <StatCard
                                label={t.netBalance}
                                value={<span dir="ltr">{formatAmount(summary.balance, locale)}</span>}
                                icon={<TargetIcon className="h-5 w-5" />}
                                tone={netBalance < 0 ? 'amber' : 'orange'}
                            />
                            <StatCard
                                label={t.totalEntries}
                                value={<span dir="ltr">{formatNumber(summary.entries, locale)}</span>}
                                hint={`${t.accountsCountHint}: ${formatNumber(summary.accounts, locale)}`}
                                icon={<FileChartIcon className="h-5 w-5" />}
                                tone="emerald"
                            />
                        </StatGrid>
                    </div>

                    <section className={`${cardClass} mt-6 overflow-hidden`}>
                        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-divider px-5 py-4">
                            <div>
                                <h2 className="text-base font-semibold text-ink">{t.entriesTitle}</h2>
                                <p className="mt-0.5 text-xs font-medium text-muted">{t.entriesSubtitle}</p>
                            </div>
                            <span className="rounded-sm bg-soft px-2 py-1 text-xs font-medium text-body">
                                {formatNumber(summary.entries, locale)} {t.entriesCountLabel}
                            </span>
                        </div>

                        {entries.length === 0 ? (
                            <div className="flex flex-col items-center px-6 py-12 text-center">
                                <span className="flex h-14 w-14 items-center justify-center rounded-lg bg-soft text-muted">
                                    <FileChartIcon className="h-6 w-6" />
                                </span>
                                <h3 className="mt-4 text-base font-semibold text-ink">{t.noEntriesTitle}</h3>
                                <p className="mt-1.5 max-w-sm text-sm leading-7 text-muted">{t.noEntriesText}</p>
                                {accounts.length > 0 && (
                                    <Link href="/accounting/entries/create" className={`${primaryButton} mt-5`}>
                                        <PlusIcon className="h-4 w-4" />
                                        {t.recordEntry}
                                    </Link>
                                )}
                            </div>
                        ) : (
                            <div className="overflow-x-auto">
                                <table className="w-full min-w-[860px] border-collapse">
                                    <thead className="bg-canvas">
                                        <tr className="border-b border-divider">
                                            <th className={thClass}>{t.colDate}</th>
                                            <th className={thClass}>{t.number}</th>
                                            <th className={thClass}>{t.status}</th>
                                            <th className={thClass}>{t.colDescription}</th>
                                            <th className={thClass}>{t.colAmount}</th>
                                            <th className={thEndClass}>{t.colActions}</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {entries.map((entry) => (
                                            <tr
                                                key={entry.id}
                                                className="border-b border-divider transition last:border-0 hover:bg-canvas/70"
                                            >
                                                <td
                                                    className={`${tdClass} text-xs font-medium whitespace-nowrap text-muted`}
                                                >
                                                    {formatDate(entry.entry_date, locale)}
                                                </td>
                                                <td className={tdClass}>
                                                    <Link
                                                        className="font-medium text-ink"
                                                        href={`/accounting/entries/${entry.id}`}
                                                    >
                                                        {journalNumber(entry.id)}
                                                    </Link>
                                                </td>
                                                <td className={tdClass}>
                                                    <span
                                                        className={
                                                            badgeClass +
                                                            ' ' +
                                                            (entry.status === 'posted'
                                                                ? 'bg-emerald-50 text-emerald-800'
                                                                : 'bg-amber-50 text-amber-800')
                                                        }
                                                    >
                                                        {t[entry.status]}
                                                    </span>
                                                </td>
                                                <td className={`${tdClass} max-w-[260px] text-body`}>
                                                    {entry.description}
                                                </td>
                                                <td className={`${tdClass} font-semibold text-ink`}>
                                                    <span dir="ltr">{formatAmount(entry.total, locale)}</span>
                                                </td>
                                                <td className={tdClass}>
                                                    <Link
                                                        className="font-medium text-ink"
                                                        href={`/accounting/entries/${entry.id}`}
                                                    >
                                                        {t.view}
                                                    </Link>
                                                </td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            </div>
                        )}
                        {pages > 1 && (
                            <nav className="flex items-center justify-center gap-5 py-4">
                                {page > 1 && (
                                    <Link preserveScroll href={`/accounting?page=${page - 1}`}>
                                        {locale === 'ar' ? 'السابق' : 'Previous'}
                                    </Link>
                                )}
                                <bdi>
                                    {page} / {pages}
                                </bdi>
                                {page < pages && (
                                    <Link preserveScroll href={`/accounting?page=${page + 1}`}>
                                        {locale === 'ar' ? 'التالي' : 'Next'}
                                    </Link>
                                )}
                            </nav>
                        )}
                    </section>
                    <section className={`${cardClass} mt-6 overflow-hidden`}>
                        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-divider px-5 py-4">
                            <div>
                                <h2 className="text-base font-semibold text-ink">{t.accountsTitle}</h2>
                                <p className="mt-0.5 text-xs font-medium text-muted">{t.accountsSubtitle}</p>
                            </div>
                            <span className="rounded-sm bg-soft px-2 py-1 text-xs font-medium text-body">
                                {formatNumber(accounts.length, locale)} {t.accountsCountLabel}
                            </span>
                        </div>

                        {accounts.length === 0 ? (
                            <div className="flex flex-col items-center px-6 py-12 text-center">
                                <span className="flex h-14 w-14 items-center justify-center rounded-lg bg-ink/10 text-ink">
                                    <CalculatorIcon className="h-6 w-6" />
                                </span>
                                <h3 className="mt-4 text-base font-semibold text-ink">{t.noAccountsTitle}</h3>
                                <p className="mt-1.5 max-w-sm text-sm leading-7 text-muted">{t.noAccountsText}</p>
                                <Link href="/accounting/accounts/create" className={`${primaryButton} mt-5`}>
                                    <PlusIcon className="h-4 w-4" />
                                    {t.addAccount}
                                </Link>
                            </div>
                        ) : (
                            <div className="overflow-x-auto">
                                <table className="w-full min-w-[760px] border-collapse">
                                    <thead className="bg-canvas">
                                        <tr className="border-b border-divider">
                                            <th className={thClass}>{t.colCode}</th>
                                            <th className={thClass}>{t.colName}</th>
                                            <th className={thClass}>{t.colKind}</th>
                                            <th className={thClass}>{t.colBalance}</th>
                                            <th className={thEndClass}>{t.colActions}</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {accounts.map((account) => {
                                            const depth = depthOf(account);
                                            const hasChildren =
                                                account.is_group &&
                                                accounts.some((candidate) => candidate.parent_id === account.id);

                                            return (
                                                <tr
                                                    key={account.id}
                                                    className={`border-b border-divider transition last:border-0 hover:bg-canvas/70 ${
                                                        account.is_group ? 'bg-canvas/60' : ''
                                                    }`}
                                                >
                                                    <td
                                                        className={`${tdClass} whitespace-nowrap ${
                                                            account.is_group
                                                                ? 'font-semibold text-ink'
                                                                : 'font-medium text-body'
                                                        }`}
                                                    >
                                                        <span dir="ltr">{account.code}</span>
                                                    </td>
                                                    <td className={tdClass}>
                                                        <div
                                                            className="flex items-center gap-2"
                                                            style={{ paddingInlineStart: `${depth * 1.25}rem` }}
                                                        >
                                                            {account.is_group ? (
                                                                <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-soft text-muted">
                                                                    <LayoutGridIcon className="h-3.5 w-3.5" />
                                                                </span>
                                                            ) : (
                                                                <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-line" />
                                                            )}
                                                            <span
                                                                className={
                                                                    account.is_group
                                                                        ? 'font-semibold text-ink'
                                                                        : 'font-semibold text-ink'
                                                                }
                                                            >
                                                                {accountDisplayName(account, locale)}
                                                            </span>
                                                        </div>
                                                    </td>
                                                    <td className={tdClass}>
                                                        <span
                                                            className={`${badgeClass} ${
                                                                accountKindTone[account.kind] ?? 'bg-soft text-muted'
                                                            }`}
                                                        >
                                                            {kindLabel(accountKindLabels, locale, account.kind)}
                                                        </span>
                                                    </td>
                                                    <td
                                                        className={`${tdClass} font-semibold ${
                                                            Number(account.balance) < 0
                                                                ? 'text-red-600'
                                                                : 'text-emerald-700'
                                                        }`}
                                                    >
                                                        <span dir="ltr">{formatAmount(account.balance, locale)}</span>
                                                    </td>
                                                    <td className={tdClass}>
                                                        <div className="flex items-center justify-end gap-2">
                                                            <Link
                                                                href={`/accounting/accounts/${account.id}/edit`}
                                                                aria-label={t.editAccount}
                                                                title={t.editAccount}
                                                                className={editButtonClass}
                                                            >
                                                                <PencilIcon className="h-4 w-4" />
                                                            </Link>
                                                            {!hasChildren && (
                                                                <DeleteButton
                                                                    action={`/accounting/accounts/${account.id}`}
                                                                    label={t.deleteAccount}
                                                                    confirmMessage={t.deleteAccountConfirm}
                                                                />
                                                            )}
                                                        </div>
                                                    </td>
                                                </tr>
                                            );
                                        })}
                                    </tbody>
                                </table>
                            </div>
                        )}
                    </section>
                </section>
            </PublicLayout>
        </>
    );
}
