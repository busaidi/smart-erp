import { Form, Head, Link, router } from '@inertiajs/react';
import { useState } from 'react';
import PageHeader from '../../../components/erp/PageHeader';
import { cardClass, tdClass, thClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import { accountDisplayName } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatOmr, journalNumber } from '../../../lib/format';
import type { Account } from '../../../types/erp';

type Movement = {
    journal_entry_id: number;
    entry_date: string;
    description: string;
    memo: string | null;
    reference: string | null;
    cost_center: string | null;
    debit: string;
    credit: string;
    balance: string;
};
type Row = Account & {
    opening: string;
    debit: string;
    credit: string;
    closing: string;
    amount: string;
    ledger: Movement[];
};
type Props = {
    account: number | null;
    page: number;
    has_more: boolean;
    rows: Row[];
    totals: Record<string, string>;
    from: string | null;
    to: string | null;
    cost_center: string | null;
};
const copy = {
    ar: {
        title: 'التقارير المالية',
        back: 'لوحة التحكم',
        accounting: 'المحاسبة',
        description:
            'قيود يومية مرحّلة فقط · المبالغ بالريال العُماني. الرصيد السالب في دفتر الأستاذ وميزان المراجعة دائن.',
        tabs: ['ميزان المراجعة', 'دفتر الأستاذ', 'الميزانية العمومية', 'قائمة الدخل'],
        from: 'من تاريخ',
        to: 'إلى تاريخ',
        center: 'مركز التكلفة',
        apply: 'تطبيق',
        reset: 'مسح',
        account: 'الحساب',
        opening: 'رصيد أول المدة',
        debit: 'مدين',
        credit: 'دائن',
        closing: 'رصيد آخر المدة',
        closingD: 'رصيد مدين',
        closingC: 'رصيد دائن',
        total: 'الإجمالي',
        date: 'التاريخ',
        journal: 'رقم القيد',
        memo: 'البيان',
        ref: 'المرجع',
        balance: 'الرصيد',
        all: 'كل الحسابات',
        previous: 'السابق',
        next: 'التالي',
        noMovements: 'لا توجد حركات في هذه الصفحة.',
        assets: 'الأصول',
        liabilities: 'الالتزامات',
        equity: 'حقوق الملكية',
        prior: 'نتيجة الفترات السابقة غير المقفلة',
        profit: 'صافي ربح أو خسارة الفترة',
        totalEquity: 'إجمالي حقوق الملكية',
        combined: 'إجمالي الالتزامات وحقوق الملكية',
        revenue: 'الإيرادات',
        expenses: 'المصروفات',
        empty: 'لا توجد قيود يومية مرحّلة ضمن هذه التصفية.',
        asOf: 'كما في',
        latest: 'آخر قيد مرحّل',
    },
    en: {
        title: 'Financial reports',
        back: 'Dashboard',
        accounting: 'Accounting',
        description: 'Posted journal entries only · OMR. Negative trial and ledger balances indicate credit.',
        tabs: ['Trial balance', 'General ledger', 'Balance sheet', 'Income statement'],
        from: 'From',
        to: 'Through',
        center: 'Cost center',
        apply: 'Apply',
        reset: 'Reset',
        account: 'Account',
        opening: 'Opening balance',
        debit: 'Debit',
        credit: 'Credit',
        closing: 'Closing balance',
        closingD: 'Closing debit',
        closingC: 'Closing credit',
        total: 'Total',
        date: 'Date',
        journal: 'Entry no.',
        memo: 'Description',
        ref: 'Reference',
        balance: 'Balance',
        all: 'All accounts',
        previous: 'Previous',
        next: 'Next',
        noMovements: 'No movements on this page.',
        assets: 'Assets',
        liabilities: 'Liabilities',
        equity: 'Equity',
        prior: 'Unclosed prior earnings',
        profit: 'Net profit or loss',
        totalEquity: 'Total equity',
        combined: 'Total liabilities and equity',
        revenue: 'Revenue',
        expenses: 'Expenses',
        empty: 'No posted journal entries match these filters.',
        asOf: 'As of',
        latest: 'latest posting',
    },
};
export default function Financial({ rows, totals, from, to, cost_center, account, page, has_more }: Props) {
    const locale = useLocale(),
        t = copy[locale];
    const [tab, setTab] = useState(account || page > 1 ? 1 : 0);
    const selected = account ?? 0;
    const ledger = (id: number, target = 1) =>
        router.get(
            '/reports/financial',
            { from, to, cost_center, account: id, page: target },
            { preserveState: true, preserveScroll: true, onSuccess: () => setTab(1) },
        );
    const name = (r: Row) => `${r.code} · ${accountDisplayName(r, locale)}`;
    const money = (v: string) => (
        <bdi dir="ltr" className="whitespace-nowrap tabular-nums">
            {formatOmr(v, locale)}
        </bdi>
    );
    const labels = (values: string[]) => (
        <thead className="bg-canvas">
            <tr>
                {values.map((label) => (
                    <th className={thClass} key={label}>
                        {label}
                    </th>
                ))}
            </tr>
        </thead>
    );
    const drill = (r: Row) => (
        <button type="button" className="text-start font-medium hover:text-ink" onClick={() => ledger(r.id)}>
            {name(r)}
        </button>
    );
    const summary = (label: string, value: string) => (
        <div className="flex justify-between gap-4 rounded-md bg-soft p-4 font-medium">
            <span>{label}</span>
            {money(value)}
        </div>
    );
    const group = (kind: string, label: string, total: string) => (
        <section className={`${cardClass} p-5`}>
            <h3 className="mb-3 text-lg font-medium">{label}</h3>
            {rows
                .filter((r) => r.kind === kind && Number(r.amount) !== 0)
                .map((r) => (
                    <div key={r.id} className="flex justify-between gap-3 border-t border-divider py-3 text-sm">
                        {drill(r)}
                        {money(r.amount)}
                    </div>
                ))}
            {summary(`${t.total} · ${label}`, total)}
        </section>
    );
    return (
        <PublicLayout workspace>
            <Head title={t.title} />
            <section className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader
                    backHref="/dashboard"
                    backLabel={t.back}
                    eyebrow="OMR"
                    title={t.title}
                    description={t.description}
                    action={
                        <Link className={secondaryButton} href="/accounting">
                            {t.accounting}
                        </Link>
                    }
                />
                <Form
                    action="/reports/financial"
                    method="get"
                    options={{ preserveState: true }}
                    className={`${cardClass} p-5`}
                >
                    {({ errors }) => (
                        <div className="flex flex-wrap items-end gap-4">
                            <FormField
                                type="date"
                                name="from"
                                label={t.from}
                                defaultValue={from ?? ''}
                                error={errors.from}
                            />
                            <FormField type="date" name="to" label={t.to} defaultValue={to ?? ''} error={errors.to} />
                            <FormField
                                name="cost_center"
                                label={t.center}
                                defaultValue={cost_center ?? ''}
                                maxLength={100}
                            />
                            <button type="submit" className={primaryButton}>
                                {t.apply}
                            </button>
                            <Link className={secondaryButton} href="/reports/financial">
                                {t.reset}
                            </Link>
                        </div>
                    )}
                </Form>
                <nav className="flex flex-wrap gap-2">
                    {t.tabs.map((label, i) => (
                        <button
                            type="button"
                            aria-pressed={tab === i}
                            key={label}
                            className={tab === i ? primaryButton : secondaryButton}
                            onClick={() => setTab(i)}
                        >
                            {label}
                        </button>
                    ))}
                </nav>
                <h2 className="text-xl font-semibold">
                    {t.tabs[tab]} {tab === 2 && `· ${t.asOf} ${to || t.latest}`}
                </h2>
                {!rows.length && <p className={`${cardClass} p-6`}>{t.empty}</p>}
                {tab === 0 && (
                    <div className={`${cardClass} overflow-x-auto`}>
                        <table className="w-full">
                            {labels([t.account, t.opening, t.debit, t.credit, t.closingD, t.closingC])}
                            <tbody>
                                {rows.map((r) => (
                                    <tr key={r.id} className="border-b border-divider">
                                        <td className={tdClass}>{drill(r)}</td>
                                        {[
                                            r.opening,
                                            r.debit,
                                            r.credit,
                                            Number(r.closing) > 0 ? r.closing : '0',
                                            Number(r.closing) < 0 ? r.closing.slice(1) : '0',
                                        ].map((v, i) => (
                                            <td className={tdClass} key={i}>
                                                {money(v)}
                                            </td>
                                        ))}
                                    </tr>
                                ))}
                            </tbody>
                            <tfoot className="bg-canvas font-medium">
                                <tr>
                                    <td className={tdClass} colSpan={2}>
                                        {t.total}
                                    </td>
                                    {['debit', 'credit', 'closing_debit', 'closing_credit'].map((k) => (
                                        <td key={k} className={tdClass}>
                                            {money(totals[k])}
                                        </td>
                                    ))}
                                </tr>
                            </tfoot>
                        </table>
                    </div>
                )}
                {tab === 1 && (
                    <>
                        <select
                            aria-label={t.account}
                            className="max-w-full rounded-md border border-line bg-surface p-3"
                            value={selected}
                            onChange={(e) => ledger(Number(e.target.value))}
                        >
                            <option value={0}>{t.all}</option>
                            {rows.map((r) => (
                                <option key={r.id} value={r.id}>
                                    {name(r)}
                                </option>
                            ))}
                        </select>
                        {!rows.some((r) => r.ledger.length) && <p>{t.noMovements}</p>}
                        {rows
                            .filter((r) => (selected ? selected === r.id : r.ledger.length > 0))
                            .map((r) => (
                                <section key={r.id} className={`${cardClass} overflow-x-auto p-4`}>
                                    <h3 className="mb-4 font-medium">{name(r)}</h3>
                                    {summary(t.opening, r.opening)}
                                    <table className="w-full">
                                        {labels([
                                            t.date,
                                            t.journal,
                                            t.memo,
                                            t.ref,
                                            t.center,
                                            t.debit,
                                            t.credit,
                                            t.balance,
                                        ])}
                                        <tbody>
                                            {r.ledger.map((l, i) => (
                                                <tr key={i}>
                                                    <td dir="ltr" className={tdClass}>
                                                        {l.entry_date}
                                                    </td>
                                                    <td className={tdClass}>
                                                        <Link
                                                            className="font-medium text-ink"
                                                            href={`/accounting/entries/${l.journal_entry_id}`}
                                                        >
                                                            {journalNumber(l.journal_entry_id)}
                                                        </Link>
                                                    </td>
                                                    <td className={tdClass}>{l.memo || l.description}</td>
                                                    <td className={tdClass}>{l.reference}</td>
                                                    <td className={tdClass}>{l.cost_center}</td>
                                                    {[l.debit, l.credit, l.balance].map((v, j) => (
                                                        <td className={tdClass} key={j}>
                                                            {money(v)}
                                                        </td>
                                                    ))}
                                                </tr>
                                            ))}
                                        </tbody>
                                    </table>
                                    {summary(t.closing, r.closing)}
                                </section>
                            ))}
                        {(page > 1 || has_more) && (
                            <nav className="flex items-center justify-center gap-4">
                                <button
                                    type="button"
                                    className={secondaryButton}
                                    disabled={page <= 1}
                                    onClick={() => ledger(selected, page - 1)}
                                >
                                    {t.previous}
                                </button>
                                <span>{page}</span>
                                <button
                                    type="button"
                                    className={secondaryButton}
                                    disabled={!has_more}
                                    onClick={() => ledger(selected, page + 1)}
                                >
                                    {t.next}
                                </button>
                            </nav>
                        )}
                    </>
                )}
                {tab === 2 && (
                    <div className="grid items-start gap-5 lg:grid-cols-2">
                        {group('asset', t.assets, totals.assets)}
                        <div className="space-y-4">
                            {group('liability', t.liabilities, totals.liabilities)}
                            {group('equity', t.equity, totals.equity)}
                            {summary(t.prior, totals.prior_result)}
                            {summary(t.profit, totals.profit)}
                            {summary(t.totalEquity, totals.total_equity)}
                            {summary(t.combined, totals.liabilities_and_equity)}
                        </div>
                    </div>
                )}
                {tab === 3 && (
                    <>
                        {group('revenue', t.revenue, totals.revenue)}
                        {group('expense', t.expenses, totals.expenses)}
                        {summary(t.profit, totals.profit)}
                    </>
                )}
            </section>
        </PublicLayout>
    );
}
