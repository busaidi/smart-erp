import { useEffect, useId, useRef, useState } from 'react';
import { useLocale } from '../../i18n';
import { fieldClass } from './styles';

export type Tax = {
    id: number;
    code: string;
    ar: string;
    en: string;
    side: string;
    scope: string;
    category: string;
    method: string;
    amount: string;
    included: boolean;
    compound: boolean;
    preferred: boolean;
    active: boolean;
    starts: string;
    ends: string | null;
    children: number[];
    position: number;
    bucket: string;
    box_id: string;
    refund_box: string;
    label: string;
    recover: string;
};
export const live = (tax: Tax, date: string) => tax.active && tax.starts <= date && (!tax.ends || tax.ends >= date);
// Check children too. A group can outlive one of its components.
export function lineTaxIssue(
    ids: number[],
    catalog: Tax[],
    date: string,
    requireClassification: boolean,
    ar: boolean,
    allowed?: string[],
) {
    const seen = new Set<number>();
    let classified = false;
    const byId = (id: number) => catalog.find((t) => t.id === id);
    const unavailable = (id: number) =>
        (byId(id)?.code ?? '#' + id) + (ar ? ' غير متاحة في التاريخ المحدد.' : ' is unavailable on this date.');
    for (const id of ids) {
        const parent = byId(id);
        if (!parent || !live(parent, date) || parent.side === 'internal' || parent.scope === 'services')
            return unavailable(id);
        for (const child of parent.method === 'group' ? parent.children : [id]) {
            const tax = byId(child);
            if (!tax || !live(tax, date) || tax.scope === 'services' || tax.method === 'group')
                return unavailable(child);
            if (seen.has(child))
                return ar ? 'الضريبة مكررة مباشرة أو ضمن مجموعة.' : 'A tax appears twice, directly or in a group.';
            seen.add(child);
            if (allowed && (!allowed.includes(tax.category) || ['import', 'reverse'].includes(tax.category)))
                return ar
                    ? 'تصنيف الضريبة غير متاح للإصدار في هذه الشركة.'
                    : 'This VAT category is unavailable for invoicing in this company.';
            if (tax.category === 'extra') continue;
            if (classified)
                return ar ? 'اختر تصنيف ضريبة قيمة مضافة واحدًا فقط.' : 'Choose only one VAT classification.';
            classified = true;
        }
    }
    if (seen.size > 12) return ar ? 'الحد الأقصى 12 ضريبة للسطر.' : 'A line supports up to 12 taxes.';
    if (requireClassification && !classified)
        return ar ? 'اختر تصنيف ضريبة القيمة المضافة.' : 'Choose a VAT classification.';
    return '';
}
export function TaxPicker({
    taxes,
    ids,
    change,
    title,
    disabled = false,
    issue = '',
}: {
    taxes: Tax[];
    ids: number[];
    change: (ids: number[]) => void;
    title: string;
    disabled?: boolean;
    issue?: string;
}) {
    const ar = useLocale() === 'ar';
    const errorId = useId();
    const select = useRef<HTMLSelectElement>(null);
    useEffect(() => {
        select.current?.setCustomValidity(issue);
    }, [issue, disabled]);
    const [q, query] = useState('');
    const label = (tax: Tax) =>
        `${tax.code} · ${ar ? tax.ar : tax.en}${tax.method === 'group' ? '' : ` ${Number(tax.amount)}${tax.method === 'fixed' ? ' OMR' : '%'}`}${tax.included ? (ar ? ' شامل' : ' incl.') : ''}`;
    const available = taxes.filter(
        (t) => !ids.includes(t.id) && `${t.code} ${t.ar} ${t.en}`.toLowerCase().includes(q.toLowerCase()),
    );
    return (
        <div className="min-w-0 space-y-2 text-sm">
            <span className="font-medium">{title}</span>
            <div className="flex flex-wrap gap-1">
                {ids.map((id) => {
                    const tax = taxes.find((t) => t.id === id);
                    return (
                        <button
                            type="button"
                            key={id}
                            disabled={disabled}
                            className={`rounded-md px-2 py-1 text-xs wrap-anywhere ${tax ? 'bg-ink/10' : 'bg-red-100 text-red-800'}`}
                            onClick={() => change(ids.filter((v) => v !== id))}
                        >
                            {tax ? label(tax) : `${ar ? 'غير متاحة' : 'Unavailable'} #${id}`} {disabled ? '' : '×'}
                        </button>
                    );
                })}
            </div>
            {!disabled && (
                <>
                    {taxes.length > 5 && (
                        <input
                            type="search"
                            className={fieldClass}
                            placeholder={ar ? 'بحث في الضرائب' : 'Find tax'}
                            value={q}
                            onChange={(e) => query(e.target.value)}
                        />
                    )}
                    <select
                        ref={select}
                        aria-invalid={!!issue}
                        aria-describedby={issue ? errorId : undefined}
                        onInvalid={(event) => {
                            const details = event.currentTarget.closest('details');
                            if (details) details.open = true;
                        }}
                        aria-label={title}
                        className={`${fieldClass} min-w-0`}
                        value=""
                        onChange={(e) => {
                            change([...ids, Number(e.target.value)]);
                            query('');
                        }}
                    >
                        <option value="" disabled>
                            {available.length
                                ? ar
                                    ? '＋ اختيار ضريبة'
                                    : '＋ Select tax'
                                : ar
                                  ? 'لا توجد خيارات أخرى'
                                  : 'No more options'}
                        </option>
                        {available.map((t) => (
                            <option key={t.id} value={t.id}>
                                {label(t)}
                            </option>
                        ))}
                    </select>
                </>
            )}
            {issue && (
                <p id={errorId} role="alert" className="text-sm text-red-700 dark:text-red-300">
                    {issue}
                </p>
            )}
        </div>
    );
}
