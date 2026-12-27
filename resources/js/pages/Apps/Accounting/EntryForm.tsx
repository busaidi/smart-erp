import { Form, Head, usePage } from '@inertiajs/react';
import { LinkForModule as Link, usePermission } from '../../../components/erp/AccessLink';
import { useState } from 'react';
import DeleteButton from '../../../components/erp/DeleteButton';
import PageHeader from '../../../components/erp/PageHeader';
import { cardClass, tdClass, thClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import StatusBanner from '../../../components/StatusBanner';
import { accountDisplayName } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { journalNumber, formatOmr } from '../../../lib/format';
import type { Account, AccountEntry } from '../../../types/erp';

const copy = {
    ar: {
        title: 'قيد يومية جديد',
        journal: 'قيود يومية',
        back: 'المحاسبة',
        draft: 'مسودة',
        posted: 'مرحّل',
        hint: 'احفظ القيد المتوازن كمسودة ثم راجعه قبل الترحيل. المبالغ بالريال العُماني.',
        locked: 'تم الترحيل. هذا القيد مقفل ويظهر في التقارير.',
        opening: 'قيد افتتاح بانتظار اعتماد مدير آخر من إعدادات الشركة اليوم. عند تعديله يلزم تحضير مراجعة جديدة.',
        review: 'راجع السطور قبل الترحيل. بعد الترحيل لن تتمكن من تعديل القيد أو حذفه.',
        date: 'تاريخ القيد',
        reference: 'رقم مرجعي',
        center: 'مركز التكلفة',
        description: 'البيان',
        attachment: 'مرفق اختياري (PDF، JPG، PNG حتى 5 ميغابايت)',
        download: 'تنزيل المرفق',
        remove: 'إزالة المرفق',
        account: 'الحساب',
        memo: 'بيان السطر',
        debit: 'مدين',
        credit: 'دائن',
        add: 'إضافة سطر',
        removeLine: 'حذف السطر',
        total: 'الإجمالي',
        difference: 'الفرق',
        save: 'حفظ المسودة',
        post: 'ترحيل القيد',
        edit: 'تعديل المسودة',
        del: 'حذف المسودة',
        confirm: 'هل تريد حذف المسودة بكل سطورها؟',
        choose: 'اختر حساباً',
        help: 'اختر الحساب وأدخل مبلغاً في جهة واحدة فقط لكل سطر.',
        newAccount: 'إضافة حساب',
    },
    en: {
        title: 'New journal entry',
        journal: 'Journal entries',
        back: 'Accounting',
        draft: 'Draft',
        posted: 'Posted',
        hint: 'Save a balanced draft, then review it before posting. Amounts in OMR.',
        locked: 'Posted and locked. This entry is included in reports.',
        opening:
            'A different administrator must approve this opening entry in company settings today. Edits require a new review.',
        review: 'Review the lines before posting. Posting locks this entry against editing and deletion.',
        date: 'Entry date',
        reference: 'Reference',
        center: 'Cost center',
        description: 'Description',
        attachment: 'Optional attachment (PDF, JPG, PNG up to 5 MB)',
        download: 'Download attachment',
        remove: 'Remove attachment',
        account: 'Account',
        memo: 'Line description',
        debit: 'Debit',
        credit: 'Credit',
        add: 'Add line',
        removeLine: 'Remove line',
        total: 'Total',
        difference: 'Difference',
        save: 'Save draft',
        post: 'Post entry',
        edit: 'Edit draft',
        del: 'Delete draft',
        confirm: 'Delete this draft and all lines?',
        choose: 'Choose account',
        help: 'Choose an account and enter a positive amount on one side of each line.',
        newAccount: 'Add account',
    },
};
type Line = { account_id: number; description: string | null; debit: string; credit: string };
type Props = {
    accounts: Account[];
    entry: Omit<AccountEntry, 'total'> | null;
    lines: Line[];
    review: boolean;
    source: string | null;
    opening_pending: boolean;
};
const empty: Line = { account_id: 0, description: '', debit: '', credit: '' };
const field = 'w-full rounded-md border border-line bg-surface p-3 text-sm focus:border-ink';
function baisa(value: string) {
    if (!/^\d{1,12}(\.\d{1,3})?$/.test(value)) return 0n;
    const [r, f = ''] = value.split('.');
    return BigInt(r + f.padEnd(3, '0'));
}
export default function EntryForm(props: Props) {
    return <Editor key={`${props.entry?.id}-${props.review}-${props.entry?.revision}`} {...props} />;
}
function Editor({ accounts, entry, lines, review, source, opening_pending }: Props) {
    const locale = useLocale(),
        t = copy[locale];
    const [rows, setRows] = useState(lines.length ? lines : [empty, empty]);
    const url = entry ? `/accounting/entries/${entry.id}` : '/accounting/entries';
    const title = entry ? journalNumber(entry.id) : t.title;
    const posted = entry?.status === 'posted';
    const canPost = usePermission('accounting.approve');
    const { errors } = usePage().props;
    const total = (side: 'debit' | 'credit') => rows.reduce((n, r) => n + baisa(r[side]), 0n);
    const debit = total('debit'),
        credit = total('credit');
    const valid = rows.every(
        (r) =>
            r.account_id &&
            [r.debit, r.credit].every((x) => !x || /^\d{1,12}(\.\d{1,3})?$/.test(x)) &&
            baisa(r.debit) > 0n !== baisa(r.credit) > 0n,
    );
    const display = (n: bigint) => {
        const abs = n < 0n ? -n : n;
        return formatOmr(`${n < 0n ? '-' : ''}${abs / 1000n}.${String(abs % 1000n).padStart(3, '0')}`, locale);
    };
    const change = (i: number, values: Partial<Line>) =>
        setRows(rows.map((row, j) => (j === i ? { ...row, ...values } : row)));
    const accountName = (a: Account) => `${a.code} · ${accountDisplayName(a, locale)}`;
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <section className="page-container py-7 sm:py-10">
                <StatusBanner />
                {source && (
                    <Link href={source} className="mb-4 inline-block underline">
                        {locale === 'ar' ? 'فتح مصدر القيد' : 'Open journal source'}
                    </Link>
                )}
                <PageHeader
                    backHref="/accounting"
                    backLabel={t.back}
                    eyebrow={`${t.journal} / ${posted ? t.posted : t.draft}`}
                    title={title}
                    description={posted ? t.locked : opening_pending ? t.opening : review ? t.review : t.hint}
                    action={
                        review && !posted && !source ? (
                            <>
                                <Link href={`${url}/edit`} className={secondaryButton}>
                                    {t.edit}
                                </Link>
                                <DeleteButton label={t.del} action={url} confirmMessage={t.confirm} />
                            </>
                        ) : null
                    }
                />
                {Object.values(errors).map((e, i) => (
                    <p key={i} role="alert" className="mt-3 text-red-700">
                        {e}
                    </p>
                ))}
                <Form
                    method={entry ? 'put' : 'post'}
                    action={url}
                    queryStringArrayFormat="indices"
                    className={`${cardClass} mt-6 space-y-6 p-5`}
                >
                    {({ processing }) => (
                        <>
                            {entry && <input type="hidden" name="revision" value={entry.revision} />}
                            <div className="grid gap-4 sm:grid-cols-3">
                                <FormField
                                    name="entry_date"
                                    type="date"
                                    label={t.date}
                                    required
                                    readOnly={review}
                                    defaultValue={
                                        entry?.entry_date ??
                                        new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Muscat' }).format(new Date())
                                    }
                                />
                                <FormField
                                    name="reference"
                                    label={t.reference}
                                    readOnly={review}
                                    maxLength={100}
                                    defaultValue={entry?.reference ?? ''}
                                />
                                <FormField
                                    name="cost_center"
                                    label={t.center}
                                    readOnly={review}
                                    maxLength={100}
                                    defaultValue={entry?.cost_center ?? ''}
                                />
                            </div>
                            <FormField
                                name="description"
                                label={t.description}
                                readOnly={review}
                                required
                                maxLength={255}
                                defaultValue={entry?.description ?? ''}
                            />
                            {entry?.attachment && (
                                <div className="flex gap-5">
                                    <a className="font-medium text-ink" href={`${url}/attachment`}>
                                        {t.download}
                                    </a>
                                    {!review && (
                                        <label>
                                            <input type="checkbox" name="remove_attachment" /> {t.remove}
                                        </label>
                                    )}
                                </div>
                            )}
                            {!review && (
                                <FormField
                                    type="file"
                                    name="attachment"
                                    label={t.attachment}
                                    accept=".pdf,.jpg,.jpeg,.png"
                                />
                            )}
                            {!accounts.length && (
                                <Link href="/accounting/accounts/create" className={secondaryButton}>
                                    {t.newAccount}
                                </Link>
                            )}
                            <div className="overflow-x-auto">
                                <table className="w-full min-w-[810px]">
                                    <thead className="bg-canvas">
                                        <tr>
                                            {[t.account, t.memo, t.debit, t.credit, ''].map((label) => (
                                                <th className={thClass} key={label}>
                                                    {label}
                                                </th>
                                            ))}
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {rows.map((r, i) => {
                                            const account = accounts.find((a) => a.id === r.account_id);
                                            return (
                                                <tr key={i} className="border-b border-divider">
                                                    <td className="w-1/3 py-3 pe-2 text-sm">
                                                        {review ? (
                                                            account && accountName(account)
                                                        ) : (
                                                            <select
                                                                className={`${field} max-w-80`}
                                                                aria-label={t.account}
                                                                name={`lines[${i}][account_id]`}
                                                                value={r.account_id || ''}
                                                                onChange={(e) =>
                                                                    change(i, { account_id: Number(e.target.value) })
                                                                }
                                                                required
                                                            >
                                                                <option value="">{t.choose}</option>
                                                                {accounts.map((a) => (
                                                                    <option key={a.id} value={a.id}>
                                                                        {accountName(a)}
                                                                    </option>
                                                                ))}
                                                            </select>
                                                        )}
                                                        <p className="text-xs text-red-700">
                                                            {errors[`lines.${i}.account_id`]}
                                                        </p>
                                                    </td>
                                                    <td className="pe-2 text-sm">
                                                        {review ? (
                                                            r.description
                                                        ) : (
                                                            <input
                                                                className={field}
                                                                aria-label={t.memo}
                                                                name={`lines[${i}][description]`}
                                                                maxLength={255}
                                                                value={r.description ?? ''}
                                                                onChange={(e) =>
                                                                    change(i, { description: e.target.value })
                                                                }
                                                            />
                                                        )}
                                                    </td>
                                                    {(['debit', 'credit'] as const).map((side) => (
                                                        <td key={side} className="w-1/6 pe-2 font-mono" dir="ltr">
                                                            {review ? (
                                                                formatOmr(r[side], locale)
                                                            ) : (
                                                                <input
                                                                    className={field}
                                                                    aria-label={t[side]}
                                                                    name={`lines[${i}][${side}]`}
                                                                    inputMode="decimal"
                                                                    placeholder="0.000"
                                                                    value={r[side]}
                                                                    onChange={(e) =>
                                                                        change(i, { [side]: e.target.value })
                                                                    }
                                                                />
                                                            )}
                                                        </td>
                                                    ))}
                                                    <td>
                                                        {!review && (
                                                            <button
                                                                type="button"
                                                                aria-label={t.removeLine}
                                                                className="p-2 text-xl text-red-700 disabled:opacity-20"
                                                                disabled={rows.length <= 2}
                                                                onClick={() => setRows(rows.filter((_, j) => i !== j))}
                                                            >
                                                                ×
                                                            </button>
                                                        )}
                                                    </td>
                                                </tr>
                                            );
                                        })}
                                    </tbody>
                                    <tfoot className="bg-canvas font-medium">
                                        <tr>
                                            <td colSpan={2} className={tdClass}>
                                                {t.total} · OMR
                                            </td>
                                            <td dir="ltr">{display(debit)}</td>
                                            <td dir="ltr">{display(credit)}</td>
                                            <td />
                                        </tr>
                                    </tfoot>
                                </table>
                            </div>
                            {!review && (
                                <>
                                    <div className="flex flex-wrap items-center justify-between gap-4">
                                        <button
                                            type="button"
                                            disabled={rows.length >= 100}
                                            className={secondaryButton}
                                            onClick={() => setRows([...rows, empty])}
                                        >
                                            + {t.add}
                                        </button>
                                        <span
                                            aria-live="polite"
                                            className={debit === credit ? 'text-emerald-700' : 'text-red-700'}
                                        >
                                            {t.difference}: <bdi dir="ltr">{display(debit - credit)}</bdi>
                                        </span>
                                        <button
                                            type="submit"
                                            className={`${primaryButton} disabled:opacity-50`}
                                            disabled={!valid || processing || debit !== credit}
                                        >
                                            {t.save}
                                        </button>
                                    </div>
                                    {!valid && <p className="text-sm text-muted">{t.help}</p>}
                                </>
                            )}
                        </>
                    )}
                </Form>
                {review && !posted && !opening_pending && canPost && (
                    <Form action={`${url}/post`} method="post" className="mt-5 flex justify-end">
                        {({ processing }) => (
                            <>
                                <input type="hidden" name="revision" value={entry?.revision} />
                                <button type="submit" className={primaryButton} disabled={processing}>
                                    {t.post}
                                </button>
                            </>
                        )}
                    </Form>
                )}
            </section>
        </PublicLayout>
    );
}
