import { usePricing, resolvePolicy, PolicyHint } from './SalesPolicy';
import { useEffect, useId, useRef, useState, type InputHTMLAttributes } from 'react';
import { router, usePage } from '@inertiajs/react';
import D from 'decimal.js';
import { TaxPicker, live, lineTaxIssue, type Tax } from './TaxPicker';
import type { Vendor } from './MaterialFields';
import { usePermission } from './AccessLink';
import { useLocale } from '../../i18n';
import { fieldClass } from './styles';
import { secondaryButton } from '../public/buttons';

type Product = {
    id: number;
    sku: string | null;
    barcode: string | null;
    pack_barcode: string | null;
    name: string;
    description: string | null;
    code: string | null;
    vendors: Vendor[] | null;
    unit: string;
    pack: string | null;
    factor: number;
    tracking: string;
    taxes: number[];
};
export type Spec = {
    net?: string;
    total?: string;
    tax?: string;
    charges?: { label: string }[];
    code: string;
    description: string;
    taxes: number[];
    reason: string;
    fixed: boolean;
    discount: string;
    share: string;
    pack: boolean;
    manual: boolean;
};
export function useSavedLines() {
    const {
        billing: { editor },
    } = usePage<{ billing: { editor: Editor } }>().props;
    const specs = new Map(editor.rows.map((r) => [r.id, r.spec]));
    return { specs, fullEditor: editor.enabled || editor.rows.some((r) => !!r.spec) };
}
type Row = {
    id?: number;
    item: number;
    warehouse: number;
    qty: string;
    price: string;
    tag: string;
    expires: string | null;
    expenses: string;
    spec: Spec;
};
type TaxSelection = 'automatic' | 'manual' | 'flexible';
export type Editor = {
    selection: { company: TaxSelection; overrides: [number, TaxSelection][] };
    issue: { stage: 'drafts' | 'single' | 'grouped'; allowed: string[]; selection: TaxSelection };
    items: Product[];
    rows: Row[];
    taxes: Tax[];
    maps: [number, number, number, string][];
    today: string;
    revision: string;
    terms: number | null;
    agreed_due: string | null;
    installments: { due: string; percent: string }[];
    rebate: string;
    enabled: boolean;
    legacy: string | null;
    warehouses: [number, string][];
    balances: [number, number, string, number][];
    suggestion: 'manual' | 'oldest' | 'expiry';
};
const zero = new D(0);
const num = (v: string | number) => new D(v || 0);

export function LineInput({ issue = '', ...props }: InputHTMLAttributes<HTMLInputElement> & { issue?: string }) {
    const ar = useLocale() === 'ar';
    const id = useId();
    const input = useRef<HTMLInputElement>(null);
    const [touched, touch] = useState(false);
    const [message, show] = useState('');
    useEffect(() => {
        const field = input.current!;
        field.setCustomValidity(issue);
        if (!touched) return;
        const v = field.validity;
        if (issue) show(issue);
        else if (v.valid) show('');
        else if (v.valueMissing) show(ar ? 'هذا الحقل مطلوب.' : 'This field is required.');
        else if (v.rangeUnderflow) show(ar ? `الحد الأدنى ${field.min}.` : `Minimum: ${field.min}.`);
        else if (v.rangeOverflow) show(ar ? `الحد الأقصى ${field.max}.` : `Maximum: ${field.max}.`);
        else if (v.stepMismatch)
            show(ar ? `أدخل قيمة بمضاعفات ${field.step || 1}.` : `Use increments of ${field.step || 1}.`);
        else show(ar ? 'تحقق من القيمة.' : 'Check this value.');
    }, [ar, issue, touched, props.value, props.min, props.max, props.step, props.required]);
    return (
        <>
            <input
                {...props}
                ref={input}
                aria-invalid={!!message}
                aria-describedby={message ? id : undefined}
                onBlur={() => touch(true)}
                onInvalid={(event) => {
                    const details = event.currentTarget.closest('details');
                    if (details) details.open = true;
                    touch(true);
                }}
            />
            {message && (
                <span id={id} role="alert" className="mt-1 block text-xs text-red-700 dark:text-red-300">
                    {message}
                </span>
            )}
        </>
    );
}
export function estimate(value: D, qty: D, ids: number[], taxes: Tax[], enabled: boolean, legacy: string | null) {
    if (!enabled)
        return {
            net: value,
            parts: null,
            tax: value
                .times(legacy || 0)
                .div(100)
                .toDecimalPlaces(3),
        };
    const selected = ids.flatMap((id) => {
        const t = taxes.find((x) => x.id === id);
        return t?.method === 'group' ? t.children : [id];
    });
    const parts = taxes.filter((x) => selected.includes(x.id));
    let a = new D(1),
        b = zero,
        scale = a,
        offset = b;
    const values = parts.map((x) => {
        const m = x.method === 'fixed' ? zero : a.times(x.amount).div(100);
        const c = x.method === 'fixed' ? qty.times(x.amount) : b.times(x.amount).div(100);
        const factor = a,
            constant = b;
        if (x.compound) {
            a = a.plus(m);
            b = b.plus(c);
        }
        if (x.included) {
            scale = scale.plus(m);
            offset = offset.plus(c);
        }
        return { x, m, c, factor, constant };
    });
    let net = value.minus(offset).div(scale);
    let tax = zero,
        included = zero;
    const breakdown = values.map(({ x, m, c, factor, constant }) => {
        const part = net.times(m).plus(c).toDecimalPlaces(3);
        if (x.category !== 'reverse') tax = tax.plus(part);
        if (x.included) included = included.plus(part);
        return {
            label: x.label,
            code: x.code,
            bucket: x.bucket,
            base: net.times(factor).plus(constant),
            part,
            reverse: x.category === 'reverse',
        };
    });
    net = value.minus(included);
    return { net, tax, parts: breakdown };
}
export default function OrderLines({ sale, party, date }: { sale: boolean; party: number; date?: string }) {
    const { editor, errors } = usePage<{ editor: Editor }>().props;
    const pricing = usePricing();
    const [e] = useState(editor);
    const ar = useLocale() === 'ar',
        t = (a: string, b: string) => (ar ? a : b);
    const can = usePermission(sale ? 'sales.tax_override' : 'purchases.tax_override');
    const [entity, setEntity] = useState(party),
        [day, setDay] = useState(date ?? e.today),
        [key] = useState(
            () =>
                crypto.randomUUID?.() ??
                Array.from(crypto.getRandomValues(new Uint8Array(16)), (v) => v.toString(16).padStart(2, '0')).join(''),
        );
    const [warehouse, setWarehouse] = useState(e.warehouses[0]?.[0] ?? 1),
        [schedule, setSchedule] = useState(e.installments.length > 0),
        [parts, setParts] = useState(
            e.installments.length
                ? e.installments
                : [
                      { due: '', percent: '50' },
                      { due: '', percent: '50' },
                  ],
        ),
        [agreedDue, setAgreedDue] = useState(e.agreed_due ?? ''),
        [terms, setTerms] = useState(e.terms?.toString() ?? ''),
        [rebate, setRebate] = useState(e.rebate);
    const selectionFor = (customer: number) =>
        e.enabled ? (e.selection.overrides.find(([id]) => id === customer)?.[1] ?? e.selection.company) : 'flexible';
    const selection = selectionFor(entity);
    const product = (id: number) => e.items.find((p) => p.id === id)!;
    function defaults(p: Product, customer: number): Spec {
        const vendor = p.vendors?.find((v) => v.vendor === customer);
        return {
            code: vendor?.code || p.code || p.sku || '',
            description: vendor?.description || p.description || p.name,
            taxes:
                selectionFor(customer) === 'manual'
                    ? []
                    : p.taxes.map((id) => e.maps.find(([who, from]) => who === customer && id === from)?.[2] ?? id),
            fixed: false,
            manual: selectionFor(customer) === 'manual',
            pack: false,
            discount: '0',
            share: '0',
            reason: '',
        };
    }
    const nextRow = useRef(e.rows.length);
    const [rows, set] = useState<(Row & { rowKey: number })[]>(() =>
        e.rows.map((r, index) => ({
            ...r,
            rowKey: index,
            qty: r.spec?.pack ? num(r.qty).div(product(r.item).factor).toString() : r.qty,
            spec: r.spec ?? defaults(product(r.item), party),
        })),
    );
    const [search, query] = useState('');
    const [replacement, replace] = useState<{ row: number; item: number }>();
    const taxDescription = (ids: number[], on: string) => {
        const names = ids.map((id) => {
            const tax = e.taxes.find((x) => x.id === id);
            if (!tax) return '#' + id;
            return (
                tax.code + (tax.method === 'group' ? '' : ' ' + tax.amount + (tax.method === 'fixed' ? ' OMR' : '%'))
            );
        });
        const issue = lineTaxIssue(ids, e.taxes, on, false, ar);
        return [names.join(' + ') || t('بدون تصنيف', 'Unclassified'), issue ? t('غير صالح', 'Invalid selection') : '']
            .filter(Boolean)
            .join(' · ');
    };
    const savedRows = new Map(e.rows.map((row) => [row.id, row]));
    const section = useRef<HTMLElement>(null);
    const dirty = useRef(false);
    useEffect(() => {
        if (Object.keys(errors).length) dirty.current = true;
    }, [errors]);
    useEffect(() => {
        const form = section.current?.closest('form');
        if (!form) return;
        const change = (event: Event) => {
            dirty.current = true;
            const field = event.target as HTMLInputElement;
            if (field.name === 'order_date') setDay(field.value);
            if (field.name === 'entity_id') {
                const next = Number(field.value);
                const changes = rows.flatMap((r, index) => {
                    const before = r.spec,
                        after = defaults(product(r.item), next);
                    const format = (s: Spec) => [s.code, s.description, taxDescription(s.taxes, day)].join(' · ');
                    return !before.manual &&
                        before.taxes.join() === after.taxes.join() &&
                        format(before) === format(after)
                        ? []
                        : [`${index + 1}: ${format(before)} → ${format(after)}`];
                });
                if (
                    changes.length &&
                    !window.confirm(
                        t(
                            'تغيير الجهة يعيد تحميل الأكواد والأوصاف. سنحتفظ بالاختيارات اليدوية للمراجعة ما لم تفرض السياسة الاختيار التلقائي. راجع أدناه القيم الحالية وقواعد الجهة الجديدة. متابعة؟',
                            'Changing party updates codes and descriptions. Manual taxes stay for review unless automatic selection is mandatory. Compare current values and new party rules below. Continue?',
                        ) +
                            '\n' +
                            changes.slice(0, 8).join('\n') +
                            (changes.length > 8 ? `\n+${changes.length - 8}` : ''),
                    )
                ) {
                    field.value = String(entity);
                    return;
                }
                setEntity(next);
                set(
                    rows.map((r) => {
                        const original = defaults(product(r.item), next);
                        const keep = r.spec.manual && selectionFor(next) !== 'automatic' && can;
                        return {
                            ...r,
                            spec: {
                                ...r.spec,
                                description: original.description,
                                code: original.code,
                                taxes: keep ? r.spec.taxes : original.taxes,
                                manual: keep || original.manual,
                                reason: '',
                            },
                        };
                    }),
                );
            }
        };
        const before = (ev: BeforeUnloadEvent) => {
            if (dirty.current) ev.preventDefault();
        };
        const submit = () => {
            dirty.current = false;
        };
        window.addEventListener('beforeunload', before);
        const stop = router.on('before', (event) => {
            if (
                dirty.current &&
                event.detail.visit.method === 'get' &&
                !window.confirm(t('توجد تعديلات لم تُحفظ. مغادرة الصفحة؟', 'Leave without saving your changes?'))
            )
                event.preventDefault();
        });
        form.addEventListener('change', change);
        form.addEventListener('submit', submit);
        return () => {
            stop();
            form.removeEventListener('change', change);
            form.removeEventListener('submit', submit);
            window.removeEventListener('beforeunload', before);
        };
    }, [entity, rows, e, ar, day, can]);
    const choices = e.items.filter((p) =>
        [p.name, p.sku, p.barcode, p.pack_barcode, defaults(p, entity).code].some((s) =>
            s?.toLowerCase().includes(search.trim().toLowerCase()),
        ),
    );
    const add = (p: Product) => {
        dirty.current = true;
        const spec = defaults(p, entity);
        spec.pack = !!p.pack && p.pack_barcode === search.trim();
        set([
            ...rows,
            {
                rowKey: nextRow.current++,
                item: p.id,
                qty: '1',
                price: resolvePolicy(pricing, entity, p.id).price ?? '',
                expires: null,
                expenses: '0',
                tag: '',
                warehouse,
                spec,
            },
        ]);
        query('');
    };
    const values = rows.map((r) => {
        const qty = num(r.qty).times(r.spec.pack ? product(r.item).factor : 1),
            gross = qty.times(num(r.price));
        const value = r.spec.fixed
            ? gross.minus(num(r.spec.discount))
            : gross
                  .times(num(100).minus(num(r.spec.discount)))
                  .div(100)
                  .toDecimalPlaces(3);
        return { qty, gross, value };
    });
    const total = values.reduce((s, r) => s.plus(r.value), zero);
    let used = zero,
        running = zero,
        net = zero,
        tax = zero,
        gross = zero;
    const groups = new Map<string, D>();
    const preview = values.map(({ value, qty, gross: g }, i) => {
        running = running.plus(value);
        gross = gross.plus(g);
        const share =
            total.isPositive() && !total.isZero() ? running.times(num(rebate)).div(total).toDecimalPlaces(3) : zero;
        const calc = estimate(value.minus(share.minus(used)), qty, rows[i].spec.taxes, e.taxes, e.enabled, e.legacy);
        used = share;
        net = net.plus(calc.net);
        tax = tax.plus(calc.tax);
        for (const x of calc.parts ?? []) {
            const label = x.bucket + (x.reverse ? t(' (احتساب عكسي)', ' (reverse charge)') : '');
            groups.set(label, (groups.get(label) ?? zero).plus(x.part));
        }
        return { ...calc, qty };
    });
    const warehouses = e.warehouses.map(([id, n]) => (
        <option key={id} value={id}>
            {n}
        </option>
    ));
    const data = JSON.stringify({
        rows: rows.map((r) => ({
            id: r.id,
            item: r.item,
            warehouse: r.warehouse,
            qty: r.qty,
            price: r.price,
            tag: r.tag,
            expires: r.expires,
            expenses: r.expenses || '0',
            spec: {
                description: r.spec.description,
                taxes: r.spec.taxes,
                reason: r.spec.reason,
                pack: r.spec.pack,
                fixed: r.spec.fixed,
                discount: r.spec.discount || '0',
            },
        })),
        revision: e.revision,
        installments: schedule ? parts : [],
        agreed_due: schedule ? null : agreedDue || null,
        terms: schedule || terms === '' ? null : Number(terms),
        rebate: rebate || '0',
        key,
    });
    const taxes = e.taxes.filter((x) => live(x, day) && x.scope !== 'services' && x.side !== 'internal');
    return (
        <section
            ref={section}
            className="space-y-4 border-y border-divider py-6 text-sm"
            onKeyDown={(event) => {
                if (
                    event.key === 'Enter' &&
                    event.target instanceof HTMLInputElement &&
                    event.target.type !== 'search'
                ) {
                    event.preventDefault();
                    const controls = Array.from(
                        section.current!.querySelectorAll<HTMLElement>('input:not([type="hidden"]),select,textarea'),
                    ).filter((field) => field.getClientRects().length && !field.matches(':disabled'));
                    controls[controls.indexOf(event.target) + 1]?.focus();
                }
            }}
        >
            <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="text-lg font-semibold">
                    {t('بنود الطلب', 'Order lines')} · {rows.length}
                </h2>
                {rows.length > 1 && (
                    <div className="flex gap-4 text-sm">
                        {[false, true].map((open) => (
                            <button
                                type="button"
                                key={String(open)}
                                className="py-2 underline underline-offset-4"
                                onClick={() =>
                                    section.current
                                        ?.querySelectorAll<HTMLDetailsElement>('details[data-fields]')
                                        .forEach((el) => {
                                            el.open = open;
                                        })
                                }
                            >
                                {open ? t('توسيع الكل', 'Expand all') : t('طي الكل', 'Collapse all')}
                            </button>
                        ))}
                    </div>
                )}
            </div>
            <input type="hidden" name="data" value={data} />
            <div className="grid items-end gap-3 md:grid-cols-3">
                <label>
                    {t('المستودع الافتراضي', 'Default warehouse')}
                    <select
                        className={fieldClass}
                        value={warehouse}
                        onChange={(ev) => setWarehouse(Number(ev.target.value))}
                    >
                        {warehouses}
                    </select>
                </label>
                <label>
                    {t('مهلة الدفع بالأيام', 'Payment days')}
                    <LineInput
                        className={fieldClass}
                        type="number"
                        min="0"
                        max="3650"
                        placeholder={t('حسب الجهة', 'From party')}
                        disabled={schedule}
                        value={terms}
                        onChange={(ev) => {
                            setTerms(ev.target.value);
                            if (ev.target.value) setAgreedDue('');
                        }}
                    />
                </label>
                <label>
                    {t('أو تاريخ الاستحقاق المتفق عليه', 'Or agreed due date')}
                    <LineInput
                        type="date"
                        min={day}
                        className={fieldClass}
                        disabled={schedule}
                        value={agreedDue}
                        onChange={(ev) => {
                            setAgreedDue(ev.target.value);
                            if (ev.target.value) setTerms('');
                        }}
                    />
                </label>
                <p className="pb-3 text-muted">
                    {e.enabled
                        ? selection === 'automatic'
                            ? t('ضريبة المادة تلقائية ومقفلة', 'Automatic item taxes locked')
                            : selection === 'manual'
                              ? t(
                                    'اختر الضرائب يدويًا لكل بند وأدخل السبب',
                                    'Select taxes manually for each line and give the reason',
                                )
                              : t('ضرائب حسب المادة', 'Item taxes')
                        : e.legacy != null
                          ? `${t('نسبة موحدة', 'Flat rate')} ${e.legacy}%`
                          : t('الضريبة معطّلة', 'Tax disabled')}
                </p>
            </div>
            <div className="space-y-3 rounded-lg border border-line p-3">
                <label className="flex items-center gap-2 font-semibold">
                    <input type="checkbox" checked={schedule} onChange={(ev) => setSchedule(ev.target.checked)} />
                    {t('جدول أقساط لكل فاتورة', 'Installment schedule for each invoice')}
                </label>
                {schedule && (
                    <>
                        <p className="text-muted">
                            {t(
                                'أدخل تواريخ متصاعدة ونسبًا مجموعها 100٪. يوزع السداد على الأقدم أولًا.',
                                'Enter increasing dates and shares totaling 100%. Payments cover the oldest installment first.',
                            )}
                        </p>
                        {parts.map((part, index) => (
                            <div className="grid items-end gap-2 sm:grid-cols-3" key={index}>
                                <label>
                                    {t('استحقاق القسط', 'Installment due')} {index + 1}
                                    <LineInput
                                        className={fieldClass}
                                        required
                                        min={day}
                                        type="date"
                                        value={part.due}
                                        onChange={(ev) =>
                                            setParts(
                                                parts.map((p, i) => (i === index ? { ...p, due: ev.target.value } : p)),
                                            )
                                        }
                                    />
                                </label>
                                <label>
                                    {t('النسبة', 'Share')} %
                                    <LineInput
                                        className={fieldClass}
                                        required
                                        type="number"
                                        step="0.001"
                                        min="0.001"
                                        max="100"
                                        value={part.percent}
                                        onChange={(ev) =>
                                            setParts(
                                                parts.map((p, i) =>
                                                    i === index ? { ...p, percent: ev.target.value } : p,
                                                ),
                                            )
                                        }
                                    />
                                </label>
                                <button
                                    type="button"
                                    className={secondaryButton}
                                    disabled={parts.length <= 2}
                                    onClick={() => setParts(parts.filter((_, i) => index !== i))}
                                >
                                    {t('حذف القسط', 'Remove installment')}
                                </button>
                            </div>
                        ))}
                        <div className="flex flex-wrap items-center gap-3">
                            <button
                                type="button"
                                className={secondaryButton}
                                disabled={parts.length >= 120}
                                onClick={() => setParts([...parts, { due: '', percent: '' }])}
                            >
                                {t('إضافة قسط', 'Add installment')}
                            </button>
                            <span>
                                {t('المجموع', 'Total')}{' '}
                                <bdi>{parts.reduce((sum, p) => sum.plus(p.percent || 0), new D(0)).toString()}%</bdi>
                            </span>
                        </div>
                    </>
                )}
            </div>
            <div className="grid gap-2 sm:grid-cols-2">
                <input
                    type="search"
                    data-search="items"
                    className={fieldClass}
                    placeholder={t('اسم المادة أو الكود أو الباركود', 'Item name, code or barcode')}
                    value={search}
                    onChange={(ev) => query(ev.target.value)}
                    onKeyDown={(ev) => {
                        if (ev.key === 'Enter') {
                            ev.preventDefault();
                            if (choices.length === 1) add(choices[0]);
                        }
                    }}
                />
                <select
                    data-add="item"
                    aria-label={t('إضافة سطر', 'Add line')}
                    value=""
                    className={`${fieldClass} min-w-0`}
                    onChange={(ev) => add(product(Number(ev.target.value)))}
                >
                    <option value="" disabled>
                        {choices.length
                            ? t('＋ إضافة سطر · اختر المادة', '＋ Add line · Select item')
                            : t('لا توجد مواد مطابقة', 'No matching items')}
                    </option>
                    {choices.map((p) => (
                        <option key={p.id} value={p.id}>
                            {p.name} · {defaults(p, entity).code}
                        </option>
                    ))}
                </select>
            </div>
            {search &&
                choices.slice(0, 5).map((p) => (
                    <button type="button" key={p.id} className="me-4 underline" onClick={() => add(p)}>
                        ＋ {p.name} · {defaults(p, entity).code}
                    </button>
                ))}
            {rows.map((r, i) => {
                const policy = resolvePolicy(pricing, entity, r.item);
                const p = product(r.item),
                    s = r.spec;
                const update = (change: Partial<Row>) => {
                    dirty.current = true;
                    set(rows.map((v, k) => (i === k ? { ...v, ...change } : v)));
                };
                const spec = (change: Partial<Spec>) => update({ spec: { ...s, ...change } });
                const available =
                    e.balances.find(([item, wh, tag]) => item === p.id && wh === r.warehouse && tag === r.tag)?.[3] ??
                    0;
                const { net: n, tax: a, qty } = preview[i];
                const lot =
                    sale && p.tracking === 'batch' && e.suggestion !== 'manual'
                        ? e.balances.find(
                              ([item, wh, tag, free]) =>
                                  item === p.id && wh === r.warehouse && tag && free >= Number(qty),
                          )
                        : undefined;
                const original = defaults(p, entity);
                const saved = r.id ? savedRows.get(r.id) : undefined;
                const priorDay = date ?? e.today;
                const review =
                    saved?.spec?.manual &&
                    (saved.item !== r.item ||
                        day !== priorDay ||
                        entity !== party ||
                        saved.spec.taxes.join() !== s.taxes.join());
                const candidate =
                    replacement?.row === r.rowKey && replacement.item ? product(replacement.item) : undefined;
                const changeItem = (next: Product, keep: boolean) => {
                    const spec = defaults(next, entity);
                    if (keep) {
                        spec.manual = selection === 'manual' || spec.taxes.join() !== s.taxes.join();
                        spec.taxes = s.taxes;
                    }
                    update({
                        item: next.id,
                        spec,
                        qty: '1',
                        tag: '',
                        expires: null,
                        expenses: '0',
                        price: resolvePolicy(pricing, entity, next.id).price ?? '',
                    });
                    replace(undefined);
                };
                return (
                    <article
                        data-line={i}
                        className="space-y-3 rounded-md border border-line bg-canvas p-3 open:bg-surface sm:p-4"
                        key={r.rowKey}
                    >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <strong className="wrap-anywhere">
                                {i + 1}. {p.name} <bdi>{s.code}</bdi>
                            </strong>
                            <div className="flex gap-4">
                                <button
                                    type="button"
                                    className="underline"
                                    onClick={() => {
                                        dirty.current = true;
                                        set([...rows, { ...r, rowKey: nextRow.current++, id: undefined }]);
                                    }}
                                >
                                    {t('نسخ', 'Copy')}
                                </button>
                                <button
                                    type="button"
                                    className="text-red-700"
                                    onClick={() => {
                                        dirty.current = true;
                                        set(rows.filter((_, k) => k !== i));
                                    }}
                                >
                                    {t('حذف', 'Remove')}
                                </button>
                            </div>
                        </div>
                        {e.items.length > 1 && (
                            <button
                                type="button"
                                className="underline"
                                onClick={() => replace({ row: r.rowKey, item: 0 })}
                            >
                                {t('تغيير المادة', 'Change item')}
                            </button>
                        )}
                        {replacement?.row === r.rowKey && (
                            <fieldset className="space-y-2 rounded-md bg-soft p-3" data-change-item="">
                                <legend>{t('مراجعة المادة البديلة', 'Review replacement item')}</legend>
                                <select
                                    className={fieldClass}
                                    aria-label={t('المادة البديلة', 'Replacement item')}
                                    value={replacement.item}
                                    onChange={(ev) => replace({ row: r.rowKey, item: Number(ev.target.value) })}
                                >
                                    <option value={0} disabled>
                                        {t('اختر المادة', 'Choose item')}
                                    </option>
                                    {e.items
                                        .filter((other) => other.id !== r.item)
                                        .map((other) => (
                                            <option key={other.id} value={other.id}>
                                                {other.name} · {defaults(other, entity).code}
                                            </option>
                                        ))}
                                </select>
                                {candidate && (
                                    <>
                                        <p>
                                            {t(
                                                'ستعود الكمية إلى وحدة واحدة وتُعاد تهيئة السعر والخصم والتتبع والمصاريف.',
                                                'Quantity resets to one unit. Price, discount, tracking and expenses reset.',
                                            )}
                                        </p>
                                        {e.enabled && (
                                            <div className="space-y-1 wrap-anywhere">
                                                <p>
                                                    {p.name} · {taxDescription(s.taxes, day)}
                                                </p>
                                                <p>
                                                    {candidate.name} ·{' '}
                                                    {taxDescription(defaults(candidate, entity).taxes, day)}
                                                </p>
                                            </div>
                                        )}
                                        <button
                                            type="button"
                                            className="me-4 underline"
                                            onClick={() => changeItem(candidate, false)}
                                        >
                                            {t('تطبيق إعدادات المادة', 'Apply item settings')}
                                        </button>
                                        {e.enabled &&
                                            s.manual &&
                                            can &&
                                            selection !== 'automatic' &&
                                            !lineTaxIssue(s.taxes, e.taxes, day, true, ar) && (
                                                <button
                                                    type="button"
                                                    className="me-4 underline"
                                                    onClick={() => changeItem(candidate, true)}
                                                >
                                                    {t('تغيير المادة وإبقاء الضرائب', 'Change item and keep taxes')}
                                                </button>
                                            )}
                                    </>
                                )}
                                <button type="button" className="underline" onClick={() => replace(undefined)}>
                                    {t('إلغاء', 'Cancel')}
                                </button>
                            </fieldset>
                        )}
                        {e.enabled && (review || (s.manual && (day !== priorDay || entity !== party))) && (
                            <div data-tax-review="" className="space-y-1 rounded-md bg-soft p-3 wrap-anywhere">
                                <p className="font-semibold">
                                    {t('راجع اختيار الضريبة قبل الحفظ', 'Review tax selection before saving')}
                                </p>
                                <p>
                                    {t('السابق', 'Previous')} · {priorDay} ·{' '}
                                    {taxDescription(saved?.spec?.taxes ?? s.taxes, priorDay)}
                                </p>
                                <p>
                                    {t('الحالي', 'Current')} · {day} · {taxDescription(s.taxes, day)}
                                </p>
                                <p>
                                    {t('قواعد المادة والجهة', 'Item and party rules')} ·{' '}
                                    {taxDescription(original.taxes, day)}
                                </p>
                            </div>
                        )}
                        <details open data-fields="" className="space-y-2">
                            <summary className="cursor-pointer py-1 text-muted wrap-anywhere">
                                {t('تفاصيل السطر', 'Line details')} ·{' '}
                                <bdi>
                                    {r.qty || '—'} {s.pack ? p.pack : p.unit}
                                </bdi>
                                {' · '}
                                <bdi dir="ltr">
                                    {r.price || '—'} OMR / {p.unit}
                                </bdi>
                                {e.enabled && (
                                    <span className="mt-1 block text-xs">
                                        {s.taxes
                                            .map((id) => e.taxes.find((x) => x.id === id)?.code ?? '#' + id)
                                            .join(' · ') || t('بدون تصنيف', 'Unclassified')}
                                        {s.manual && ' · ' + t('اختيار يدوي', 'Manual selection')}
                                    </span>
                                )}
                            </summary>
                            <div className="grid grid-cols-2 gap-3 lg:grid-cols-6">
                                <label className="col-span-2">
                                    {t('الوصف', 'Description')}
                                    <LineInput
                                        className={fieldClass}
                                        value={s.description}
                                        onChange={(ev) => spec({ description: ev.target.value })}
                                    />
                                </label>
                                <label>
                                    {t('الوحدة', 'Unit')}
                                    <select
                                        className={fieldClass}
                                        value={s.pack ? 'pack' : 'unit'}
                                        onChange={(ev) => spec({ pack: ev.target.value === 'pack' })}
                                    >
                                        <option value="unit">{p.unit}</option>
                                        {p.pack && (
                                            <option value="pack">
                                                {p.pack} × {p.factor}
                                            </option>
                                        )}
                                    </select>
                                </label>
                                <label>
                                    {t('الكمية', 'Quantity')}
                                    <LineInput
                                        type="number"
                                        data-col="quantity"
                                        issue={
                                            r.qty && (!qty.isInteger() || qty.gt(2147483647))
                                                ? t(
                                                      'أدخل كمية تتحول إلى وحدات صحيحة ضمن الحد المسموح.',
                                                      'Use a whole base quantity within the allowed range.',
                                                  )
                                                : p.tracking === 'serial' && !qty.eq(1)
                                                  ? t('وحدة واحدة لكل رقم تسلسلي', 'One unit per serial number')
                                                  : ''
                                        }
                                        className={fieldClass}
                                        min={s.pack ? '0.000001' : '1'}
                                        max="2147483647"
                                        step={s.pack ? '0.000001' : '1'}
                                        required
                                        value={r.qty}
                                        onChange={(ev) => update({ qty: ev.target.value })}
                                    />
                                </label>
                                <label>
                                    {sale ? t('السعر', 'Price') : t('التكلفة', 'Cost')} / {p.unit}
                                    <LineInput
                                        data-col="price"
                                        required
                                        className={fieldClass}
                                        type="number"
                                        min="0.001"
                                        step="0.001"
                                        max="9999999999"
                                        readOnly={!!policy.rule?.list_name}
                                        value={r.price}
                                        onChange={(ev) => update({ price: ev.target.value })}
                                    />
                                    {sale && <PolicyHint customer={entity} item={r.item} />}
                                    {policy.price && num(policy.price).cmp(num(r.price)) !== 0 && (
                                        <button
                                            type="button"
                                            className="underline"
                                            onClick={() => update({ price: policy.price! })}
                                        >
                                            {t('تطبيق سعر القائمة', 'Apply list price')}
                                        </button>
                                    )}
                                </label>
                                <label>
                                    {t('الخصم', 'Discount')}
                                    <div className="flex items-start">
                                        <div className="min-w-0 flex-1">
                                            <LineInput
                                                className={`${fieldClass} min-w-0`}
                                                type="number"
                                                step=".001"
                                                min="0"
                                                max={s.fixed ? values[i].gross.toString() : 100}
                                                value={s.discount}
                                                onChange={(ev) => spec({ discount: ev.target.value })}
                                            />
                                        </div>
                                        <select
                                            aria-label={t('نوع الخصم', 'Discount type')}
                                            value={s.fixed ? 'OMR' : '%'}
                                            onChange={(ev) => spec({ fixed: ev.target.value === 'OMR' })}
                                        >
                                            <option>%</option>
                                            <option>OMR</option>
                                        </select>
                                    </div>
                                </label>
                                <label className="col-span-2">
                                    {t('المستودع', 'Warehouse')}
                                    <select
                                        className={fieldClass}
                                        value={r.warehouse}
                                        onChange={(ev) => update({ warehouse: Number(ev.target.value) })}
                                    >
                                        {warehouses}
                                    </select>
                                </label>
                                {p.tracking !== 'plain' && (
                                    <label className="col-span-2">
                                        {t('الدفعة / التسلسل', 'Batch / serial')}
                                        <LineInput
                                            className={fieldClass}
                                            required
                                            value={r.tag}
                                            issue={
                                                r.tag && !r.tag.trim()
                                                    ? t('أدخل رمز التتبع.', 'Enter a tracking code.')
                                                    : ''
                                            }
                                            onChange={(ev) => update({ tag: ev.target.value })}
                                        />
                                    </label>
                                )}
                                {lot && r.tag !== lot[2] && (
                                    <button
                                        type="button"
                                        className={secondaryButton}
                                        onClick={() => update({ tag: lot[2] })}
                                    >
                                        {e.suggestion === 'expiry'
                                            ? t('اقتراح الأقرب انتهاءً', 'Suggest earliest expiry')
                                            : t('اقتراح الأقدم دخولًا', 'Suggest first received')}{' '}
                                        · <bdi>{lot[2]}</bdi> ({lot[3]})
                                    </button>
                                )}
                                {!sale && p.tracking === 'batch' && (
                                    <label className="col-span-2">
                                        {t('الصلاحية', 'Expiry')}
                                        <LineInput
                                            className={fieldClass}
                                            type="date"
                                            required
                                            value={r.expires ?? ''}
                                            onChange={(ev) => update({ expires: ev.target.value || null })}
                                        />
                                    </label>
                                )}
                                {!sale && (
                                    <label className="col-span-2">
                                        {t('مصاريف السطر الإضافية', 'Additional landed costs')}
                                        <LineInput
                                            type="number"
                                            className={fieldClass}
                                            min={0}
                                            step=".001"
                                            value={r.expenses}
                                            onChange={(ev) => update({ expenses: ev.target.value })}
                                        />
                                    </label>
                                )}
                                {e.enabled && (
                                    <div className="col-span-2 space-y-2">
                                        <TaxPicker
                                            taxes={taxes}
                                            issue={lineTaxIssue(s.taxes, e.taxes, day, selection === 'manual', ar)}
                                            title={t('الضرائب', 'Taxes')}
                                            ids={s.taxes}
                                            disabled={!can || selection === 'automatic'}
                                            change={(ids) =>
                                                spec({
                                                    taxes: ids,
                                                    manual:
                                                        selection === 'manual' || ids.join() !== original.taxes.join(),
                                                })
                                            }
                                        />
                                        {e.maps
                                            .filter(([who, from]) => who === entity && p.taxes.includes(from))
                                            .map(([, from, to, why]) => (
                                                <p className="text-muted" key={from}>
                                                    {t('حسب الجهة', 'Party rule')}:{' '}
                                                    {e.taxes.find((x) => x.id === from)?.code} →{' '}
                                                    {e.taxes.find((x) => x.id === to)?.code} · {why}
                                                </p>
                                            ))}
                                        {selection === 'automatic' && s.taxes.join() !== original.taxes.join() && (
                                            <button
                                                type="button"
                                                className="underline"
                                                onClick={() =>
                                                    spec({
                                                        taxes: original.taxes,
                                                        manual: false,
                                                        reason: '',
                                                    })
                                                }
                                            >
                                                {t('تطبيق الضرائب التلقائية الحالية', 'Apply current automatic taxes')}
                                            </button>
                                        )}
                                        {(review ||
                                            ((s.manual || selection === 'manual') &&
                                                selection !== 'automatic' &&
                                                can)) && (
                                            <>
                                                {s.manual && selection === 'flexible' && can && (
                                                    <button
                                                        className="underline"
                                                        type="button"
                                                        onClick={() =>
                                                            spec({
                                                                taxes: original.taxes,
                                                                manual: false,
                                                                reason: '',
                                                            })
                                                        }
                                                    >
                                                        {t('استعادة ضرائب المادة', 'Restore item taxes')}
                                                    </button>
                                                )}
                                                <LineInput
                                                    required
                                                    className={fieldClass}
                                                    placeholder={t('سبب تغيير الضريبة', 'Tax change reason')}
                                                    value={s.reason}
                                                    issue={
                                                        s.reason && !s.reason.trim()
                                                            ? t('أدخل سبب التغيير.', 'Enter a reason for the change.')
                                                            : ''
                                                    }
                                                    onChange={(ev) => spec({ reason: ev.target.value })}
                                                />
                                            </>
                                        )}
                                        {!s.taxes.length && (
                                            <p className="text-amber-700">
                                                {t('يلزم التصنيف قبل الفوترة', 'Classification required to invoice')}
                                            </p>
                                        )}
                                    </div>
                                )}
                            </div>
                        </details>
                        {n.lt(0) && (
                            <p className="text-red-700">
                                {t('راجع الخصم والضرائب الشاملة', 'Check discount and included taxes')}
                            </p>
                        )}
                        <div className="flex flex-wrap justify-between gap-2 text-sm">
                            <span
                                className={
                                    !qty.isInteger() || (sale && qty.gt(available)) ? 'text-amber-700' : 'text-muted'
                                }
                            >
                                {qty.toString()} {p.unit} {sale && ` · ${t('المتاح', 'Available')}: ${available}`}
                            </span>
                            <details>
                                <summary className="cursor-pointer">
                                    {t('الصافي', 'Net')} {n.toFixed(3)} · {t('الضريبة', 'Tax')} {a.toFixed(3)} ·{' '}
                                    <strong dir="ltr">{n.plus(a).toFixed(3)} OMR</strong>
                                </summary>
                                {preview[i].parts?.map(({ code, label, base, part, reverse }, k) => (
                                    <p key={k} className="mt-1 text-xs text-muted">
                                        {code} · {label} · {t('الأساس', 'Base')} {base.toFixed(3)} · {part.toFixed(3)}{' '}
                                        {reverse && t('احتساب عكسي', 'Reverse charge')}
                                    </p>
                                ))}
                                {!preview[i].parts?.length && (
                                    <p>
                                        {e.legacy != null
                                            ? `${e.legacy}%`
                                            : t('لا توجد ضرائب محتسبة', 'No taxes calculated')}
                                    </p>
                                )}
                            </details>
                        </div>
                    </article>
                );
            })}
            {rows.length > 0 && (
                <button
                    type="button"
                    className={secondaryButton}
                    onClick={() => section.current?.querySelector<HTMLInputElement>('input[type=search]')?.focus()}
                >
                    {t('＋ إضافة سطر', '＋ Add line')}
                </button>
            )}
            <div className="ms-auto max-w-md space-y-2 rounded-md border border-divider bg-soft p-4 tabular-nums">
                <label>
                    {t('خصم إضافي على الأمر (ر.ع.)', 'Additional order discount (OMR)')}
                    <LineInput
                        className={fieldClass}
                        type="number"
                        min="0"
                        max={total.toString()}
                        step=".001"
                        value={rebate}
                        onChange={(ev) => setRebate(ev.target.value)}
                    />
                </label>
                {[...groups].map(([key, value]) => (
                    <div className="flex justify-between text-muted" key={key}>
                        <span>{key}</span>
                        <bdi>{value.toFixed(3)} OMR</bdi>
                    </div>
                ))}
                {[
                    [t('قبل الخصم', 'Before discounts'), gross],
                    [t('إجمالي الخصم', 'Total discounts'), gross.minus(total).plus(num(rebate))],
                    [t('الصافي', 'Net'), net],
                    [t('الضريبة', 'Tax'), tax],
                    [t('الإجمالي التقديري', 'Estimated total'), net.plus(tax)],
                ].map(([caption, value], i) => (
                    <div
                        key={i}
                        className={`flex flex-wrap justify-between gap-2 ${i === 4 ? 'border-t border-line pt-2 text-lg font-bold' : ''}`}
                    >
                        <span>{String(caption)}</span>
                        <bdi dir="ltr">{(value as D).toFixed(3)} OMR</bdi>
                    </div>
                ))}
            </div>
            {Object.entries(errors)
                .filter(([k]) => !['order_number', 'entity_id', 'order_date', 'notes'].includes(k))
                .map(([k, v]) => (
                    <p key={k} className="text-red-700" role="alert">
                        {String(v)}
                    </p>
                ))}
        </section>
    );
}
