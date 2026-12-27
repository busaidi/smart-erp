import StatCard, { StatGrid } from '../components/erp/StatCard';
import PageHeader from '../components/erp/PageHeader';
import { Form, Head, Link, usePage } from '@inertiajs/react';
import PublicLayout from '../layouts/PublicLayout';
import { usePermission, LinkForModule } from '../components/erp/AccessLink';
import { useLocale } from '../i18n';
import { cardClass, fieldClass, tdClass, thClass } from '../components/erp/styles';
import { primaryButton, secondaryButton } from '../components/public/buttons';
import D from 'decimal.js';
import { useState } from 'react';

type Box = { box: string; base: string; input: string; output: string; blocked: string };
type Row = Box & {
    id: number;
    invoice: number;
    side: string;
    order_id: number;
    kind: string;
    party: string;
    product: string;
    tax_date: string;
    code: string;
    category: string;
};
type Report = {
    clearing?: { account_id: number; net: string }[];
    template?: { reference: string; starts: string };
    crosses_template?: boolean;
    unmapped?: string[];
    input: string;
    output: string;
    blocked: string;
    balance: string;
    unclassified: number;
    posting: boolean;
    linked: boolean;
    ledger_input: string;
    ledger_output: string;
    boxes: Box[];
    rows: Row[];
};
type Props = {
    eligible: number[];
    settlements: [number, number, boolean][];
    data: Report;
    from: string;
    to: string;
    today: string;
    version: number | null;
    periods: [number, string, string, string, number, string][];
};
const url = '/accounting/vat';
const money = (value: string) => new D(value).toFixed(3);
export default function Vat({ data, from, to, today, periods, version, settlements, eligible }: Props) {
    const ar = useLocale() === 'ar',
        t = (a: string, b: string) => (ar ? a : b),
        title = t('مركز ضريبة القيمة المضافة', 'VAT centre');
    const { errors } = usePage().props;
    const [party, filter] = useState('');
    const [unmappedOnly, setUnmappedOnly] = useState(false);
    const missingBox = (r: Row) => !r.box?.trim() || r.box.trim() === '?';
    const unclassifiedLabel = t('بلا خانة إقرار', 'Missing return box');
    const reviewLabel = version
        ? `${t('نسخة محفوظة', 'Saved version')} #${version}`
        : t('مسودة للمراجعة الداخلية', 'Draft for internal review');
    const templateLabel = data.template
        ? data.template.reference + ' · ' + data.template.starts
        : t('تجميع داخلي دون نموذج معتمد', 'Internal summary without a configured template');
    const issue = data.crosses_template
        ? t('اختر فترة يغطيها نموذج واحد.', 'Select a period covered by one template.')
        : data.unmapped?.length
          ? t('خانات خارج النموذج', 'Boxes missing from template') + ' · ' + data.unmapped.join(', ')
          : '';
    const ledgerState = !data.posting
        ? t('غير مرحّل · القيود التلقائية معطّلة.', 'Unposted · automatic posting is disabled.')
        : !data.linked
          ? t('ربط الحسابات غير مكتمل', 'Incomplete ledger mapping')
          : t('فروق حسابَي الضريبة مع الأستاذ', 'VAT account differences against the ledger');
    const differences =
        data.posting && data.linked
            ? [
                  [t('فرق المخرجات', 'Output difference'), new D(data.output).minus(data.ledger_output).toFixed(3)],
                  [t('فرق المدخلات', 'Input difference'), new D(data.input).minus(data.ledger_input).toFixed(3)],
              ]
            : [];
    const prepare = usePermission('accounting.prepare_vat'),
        close = usePermission('accounting.close_vat'),
        reopen = usePermission('accounting.reopen_vat'),
        review = usePermission('accounting.review_vat');
    const states: Record<string, string> = {
        review: t('قيد المراجعة', 'Under review'),
        closed: t('مغلقة', 'Closed'),
        returned: t('معادة', 'Returned'),
        reopened: t('أعيد فتحها', 'Reopened'),
    };
    const actions: Record<string, string> = {
        review: t('حفظ نسخة وإرسال للمراجعة', 'Save and submit for review'),
        close: t('إقفال', 'Close'),
        return: t('إرجاع للتصحيح', 'Return for correction'),
        reopen: t('إعادة فتح', 'Reopen'),
        settle: t('ربط قيد التسوية', 'Link settlement journal'),
        reverse_settlement: t('ربط قيد العكس', 'Link reversal journal'),
    };
    const metrics: [string, string][] = [
        [t('المخرجات', 'Output VAT'), data.output],
        [t('المدخلات القابلة للخصم', 'Deductible input'), data.input],
        [t('غير قابل للخصم', 'Non-deductible'), data.blocked],
        [
            new D(data.balance).lt(0) ? t('رصيد دائن', 'Credit balance') : t('المستحق', 'Payable'),
            new D(data.balance).abs().toString(),
        ],
    ];
    const fields = [t('الخانة', 'Box'), t('الأساس', 'Base'), ...metrics.slice(0, 3).map((m) => m[0])];
    const values = (b: Box) => [
        b.box === '?' ? unclassifiedLabel : b.box,
        money(b.base),
        money(b.output),
        money(b.input),
        money(b.blocked),
    ];
    const header = [
        t('التاريخ', 'Date'),
        t('المستند', 'Document'),
        t('الجهة', 'Party'),
        t('المادة', 'Item'),
        t('الرمز', 'Code'),
        ...fields,
    ];
    const row = (r: Row) => [
        r.tax_date,
        `${r.kind === 'note' ? t('إشعار', 'Note') : t('فاتورة', 'Invoice')} #${r.invoice} / ${r.id}`,
        r.party,
        r.product,
        r.code,
        ...values(r),
    ];
    async function download() {
        const { default: write } = await import('write-excel-file/browser');
        const rows = [
            [title, from, to, 'OMR'],
            [t('مستندات بلا تصنيف', 'Unclassified documents'), String(data.unclassified)],
            [ledgerState, reviewLabel],
            ...metrics.map(([k, v]) => [k, money(v)]),
            [t('نموذج الإقرار', 'Return template'), templateLabel],
            ...(issue ? [[issue]] : []),
            ...differences,
            fields,
            ...data.boxes.map(values),
            header,
            ...data.rows.map(row),
        ];
        await write(
            rows.map((cells) =>
                cells.map((value, i) =>
                    i >= cells.length - (cells.length === 2 ? 1 : 4) &&
                    cells.length !== 4 &&
                    /^-?\d+\.\d{3}$/.test(value) &&
                    value.length < 16
                        ? { value: Number(value), type: Number, format: '0.000' }
                        : { value, type: String },
                ),
            ),
        ).toFile(`VAT-${from}-${to}.xlsx`);
    }
    const action = (op: string, start: string, end: string, id?: number) => (
        <Form
            disableWhileProcessing
            action={url}
            method="post"
            className="flex flex-wrap items-end gap-2 print:hidden"
            key={op}
        >
            <input type="hidden" name="from" value={start} />
            <input type="hidden" name="to" value={end} />
            <input type="hidden" name="action" value={op} />
            {id && <input type="hidden" name="id" value={id} />}
            {['settle', 'reverse_settlement'].includes(op) && (
                <label>
                    {t('رقم القيد اليدوي المرحّل', 'Posted manual journal ID')}
                    <input type="number" min={1} required name="journal" className={fieldClass} />
                </label>
            )}
            <label>
                {t('السبب', 'Reason')}
                <input className={fieldClass} required name="reason" maxLength={250} />
            </label>
            <button className={secondaryButton}>{actions[op]}</button>
        </Form>
    );
    const panel = `${cardClass} space-y-4 p-4`;
    const overlap = periods.some(
        ([, start, end, state]) => start <= to && end >= from && ['review', 'closed'].includes(state),
    );
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <section className="page-container space-y-5 py-7 sm:py-10 text-sm print:px-0">
                <PageHeader
                    backHref="/accounting/taxes"
                    backLabel={t('دليل الضرائب', 'Tax directory')}
                    title={`${title} · OMR`}
                />
                <p>
                    {reviewLabel} ·{' '}
                    <bdi dir="ltr">
                        {from} – {to}
                    </bdi>
                </p>
                <p className="wrap-anywhere text-muted">{templateLabel}</p>
                {issue && (
                    <p role="alert" className="wrap-anywhere text-amber-800">
                        {issue}
                    </p>
                )}
                {Object.values(errors).map((v, i) => (
                    <p key={i} role="alert" className="text-red-700">
                        {String(v)}
                    </p>
                ))}
                <form className="flex flex-wrap items-end gap-3 print:hidden" action={url} key={`${from}:${to}`}>
                    <label>
                        {t('من', 'From')}
                        <input
                            className={fieldClass}
                            type="date"
                            required
                            name="from"
                            defaultValue={from}
                            max={today}
                        />
                    </label>
                    <label>
                        {t('إلى', 'To')}
                        <input className={fieldClass} type="date" required name="to" defaultValue={to} max={today} />
                    </label>
                    <button className={primaryButton}>{t('عرض', 'Apply')}</button>
                    <button type="button" className={secondaryButton} onClick={download}>
                        Excel
                    </button>
                    <button type="button" className={secondaryButton} onClick={() => window.print()}>
                        {t('طباعة', 'Print')} / PDF
                    </button>
                </form>
                <StatGrid>
                    {metrics.map(([k, v]) => (
                        <StatCard key={k} label={k} value={<bdi>{money(v)}</bdi>} />
                    ))}
                </StatGrid>
                <div className="flex flex-wrap gap-3">
                    <span>{ledgerState}</span>
                    {differences.map(([label, value]) => (
                        <span key={label} className={new D(value).isZero() ? '' : 'font-semibold text-amber-800'}>
                            {label} <bdi dir="ltr">{value} OMR</bdi>
                        </span>
                    ))}
                </div>
                {data.posting && data.clearing?.length && (
                    <details className="space-y-2 print:hidden">
                        <summary className="cursor-pointer underline">
                            {t('مبالغ تسوية الحسابات', 'Account clearing amounts')}
                        </summary>
                        {data.clearing.map((line) => (
                            <p key={line.account_id}>
                                #{line.account_id} · {new D(line.net).lt(0) ? t('دائن', 'Credit') : t('مدين', 'Debit')}{' '}
                                <bdi dir="ltr">{new D(line.net).abs().toFixed(3)} OMR</bdi>
                            </p>
                        ))}
                    </details>
                )}
                {data.unclassified > 0 && (
                    <p role="alert" className="text-amber-800">
                        {t(
                            'مستندات بلا تصنيف تفصيلي، لا يمكن اعتماد الفترة:',
                            'Documents without a classification block review:',
                        )}{' '}
                        {data.unclassified}
                    </p>
                )}
                {!data.rows.length && <p>{t('لا توجد حركة في هذه الفترة.', 'No activity in this period.')}</p>}
                {[false, true].map((detail) => (
                    <div key={String(detail)} className={`${cardClass} overflow-x-auto print:overflow-visible`}>
                        <table className="w-full print:table-fixed print:text-[9px] print:[&_td]:p-1 print:[&_th]:p-1 print:[&_th]:whitespace-normal print:[&_td]:wrap-anywhere">
                            <caption className="p-3 text-start font-bold">
                                {detail ? t('المستندات', 'Documents') : t('خانات الإقرار', 'Return boxes')}
                                {detail && (
                                    <label className="block py-2 font-normal print:hidden">
                                        {t(
                                            'تصفية التفاصيل فقط · الإجماليات والتصدير لكل الجهات',
                                            'Filter details only · totals and exports cover all parties',
                                        )}
                                        <select
                                            className={`${fieldClass} max-w-sm`}
                                            value={party}
                                            onChange={(ev) => filter(ev.target.value)}
                                        >
                                            <option value="">{t('جميع الجهات', 'All parties')}</option>
                                            {[...new Set(data.rows.map((r) => r.party))].map((name) => (
                                                <option key={name}>{name}</option>
                                            ))}
                                        </select>
                                    </label>
                                )}
                                {detail && data.unclassified > 0 && (
                                    <label className="flex items-center gap-2 py-2 font-normal print:hidden">
                                        <input
                                            type="checkbox"
                                            checked={unmappedOnly}
                                            onChange={(event) => setUnmappedOnly(event.target.checked)}
                                        />
                                        {t('عرض البنود بلا خانة إقرار فقط', 'Show only lines missing a return box')}
                                    </label>
                                )}
                            </caption>
                            <thead>
                                <tr>
                                    {(detail ? header : fields).map((h) => (
                                        <th key={h} className={thClass}>
                                            {h}
                                        </th>
                                    ))}
                                </tr>
                            </thead>
                            <tbody>
                                {(detail ? data.rows.map(row) : data.boxes.map(values)).map((cells, i) => (
                                    <tr
                                        key={i}
                                        className={`border-t border-line ${detail && ((party && data.rows[i].party !== party) || (unmappedOnly && !missingBox(data.rows[i]))) ? 'hidden print:table-row' : ''}`}
                                    >
                                        {cells.map((cell, j) => (
                                            <td key={j} className={tdClass}>
                                                {detail && j === 1 ? (
                                                    <LinkForModule
                                                        className="underline"
                                                        href={`/${data.rows[i].side === 'sale' ? 'sales' : 'purchases'}/${data.rows[i].order_id}#doc-${data.rows[i].id}`}
                                                    >
                                                        {cell}
                                                    </LinkForModule>
                                                ) : (
                                                    <bdi>{cell}</bdi>
                                                )}
                                            </td>
                                        ))}
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                ))}
                {prepare && !version && !overlap && !data.unclassified && !issue && action('review', from, to)}
                <section className={`${panel} print:hidden`}>
                    <h2 className="font-semibold">
                        {t('سجل الفترات · يلزم مراجع آخر للاعتماد', 'Period history · independent reviewer required')}
                    </h2>
                    {periods.map(([id, start, end, state, who, reason]) => (
                        <div className="space-y-3 border-t border-line pt-3" key={id}>
                            <Link href={`${url}?version=${id}`} className="underline">
                                #{id} ·{' '}
                                <bdi>
                                    {start} – {end}
                                </bdi>{' '}
                                · {states[state]}
                            </Link>
                            <p>
                                {t('أعدّها', 'Prepared by')} #{who} · {reason}
                            </p>
                            {close && state === 'review' && action('close', start, end, id)}
                            {review && state === 'review' && action('return', start, end, id)}
                            {settlements
                                .filter(([key]) => key === id)
                                .map(([, journal, reversed]) => (
                                    <p key={journal}>
                                        <LinkForModule className="underline" href={'/accounting/entries/' + journal}>
                                            {reversed
                                                ? t('عكس التسوية', 'Settlement reversal')
                                                : t('تسوية الضريبة', 'VAT settlement')}{' '}
                                            #{journal}
                                        </LinkForModule>
                                    </p>
                                ))}
                            {eligible.includes(id) && close && !settlements.some(([key]) => key === id) && (
                                <>
                                    <p className="text-muted">
                                        {t(
                                            'اربط قيدًا يدويًا يطابق مبالغ المدخلات والمخرجات وصافي التسوية بتاريخ نهاية الفترة أو بعدها. لا يُنشئ الربط قيدًا جديدًا.',
                                            'Link a manual journal matching input, output and net settlement amounts dated on or after the period end. Linking creates no additional entry.',
                                        )}
                                    </p>
                                    {action('settle', start, end, id)}
                                </>
                            )}
                            {reopen &&
                                state === 'closed' &&
                                (settlements.filter(([key]) => key === id).length === 1
                                    ? action('reverse_settlement', start, end, id)
                                    : action('reopen', start, end, id))}
                        </div>
                    ))}
                </section>
            </section>
        </PublicLayout>
    );
}
