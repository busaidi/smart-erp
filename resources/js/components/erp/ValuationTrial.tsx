import Decimal from 'decimal.js';
import { useState } from 'react';
import { cardClass, fieldClass, tdClass, thClass } from './styles';
import { useLocale } from '../../i18n';

const sample = {
    first: '10',
    firstCost: '5',
    second: '10',
    secondCost: '7',
    transfer: '5',
    issue: '12',
    returned: '2',
    standard: '6',
};
type Scenario = typeof sample;

function compare(data: Scenario) {
    const inputs = Object.entries(data);
    if (
        inputs.some(
            ([key, value]) =>
                !(key.endsWith('Cost') || key === 'standard' ? /^\d{1,9}(\.\d{1,3})?$/ : /^\d{1,9}$/).test(value),
        )
    )
        return null;
    const a = new Decimal(data.first),
        b = new Decimal(data.second);
    const costA = new Decimal(data.firstCost),
        costB = new Decimal(data.secondCost);
    const transfer = new Decimal(data.transfer),
        issue = new Decimal(data.issue),
        returned = new Decimal(data.returned);
    const standard = new Decimal(data.standard);
    if (
        a.isZero() ||
        b.isZero() ||
        standard.isZero() ||
        transfer.gt(b) ||
        issue.gt(a.plus(transfer)) ||
        returned.gt(issue)
    )
        return null;
    const total = a.mul(costA).plus(b.mul(costB));
    const company = total.div(a.plus(b));
    const site = a.mul(costA).plus(transfer.mul(costB)).div(a.plus(transfer));
    const fixed = (cost: Decimal) => (quantity: Decimal) => quantity.mul(cost);
    const fifo = (quantity: Decimal) =>
        Decimal.min(quantity, a)
            .mul(costA)
            .plus(Decimal.max(quantity.minus(a), 0).mul(costB));
    const measures = [fixed(company), fixed(site), fifo, fixed(standard)];
    const rows = measures.map((amount, i) => {
        const issued = amount(issue).toDecimalPlaces(3);
        // Returns restore the last units issued first, at the original layer costs.
        const net = amount(issue.minus(returned)).toDecimalPlaces(3);
        const carrying = i === 3 ? standard.mul(a.plus(b)) : total;
        return [issued, issued.minus(net), carrying.minus(net), total.minus(carrying)].map((v) => v.toFixed(3));
    });
    return {
        rows,
        remainingA: a.plus(transfer).minus(issue).plus(returned).toString(),
        remainingB: b.minus(transfer).toString(),
    };
}

export default function ValuationTrial() {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const [data, set] = useState(sample);
    const result = compare(data);
    const labels: Record<keyof Scenario, string> = {
        first: t('الاستلام الأول في أ', 'First receipt in A'),
        firstCost: t('تكلفة الوحدة الأولى', 'First unit cost'),
        second: t('الاستلام الثاني في ب', 'Second receipt in B'),
        secondCost: t('تكلفة الوحدة الثانية', 'Second unit cost'),
        transfer: t('كمية التحويل من ب إلى أ', 'Units transferred from B to A'),
        issue: t('كمية الصرف من أ', 'Units issued from A'),
        returned: t('كمية الرد إلى أ', 'Units returned to A'),
        standard: t('تكلفة الوحدة المعيارية', 'Standard unit cost'),
    };
    const methods = [
        t('متوسط الشركة', 'Company average'),
        t('متوسط المستودع', 'Warehouse average'),
        t('الوارد أولًا يصرف أولًا', 'FIFO'),
        t('التكلفة المعيارية', 'Standard cost'),
    ];
    return (
        <details className={`${cardClass} my-5 p-5`} data-valuation>
            <summary className="cursor-pointer font-semibold">
                {t('محاكاة تقييم المخزون', 'Inventory valuation trial')}
            </summary>
            <p className="my-4 text-sm leading-6 text-muted">
                {t(
                    'مثال معزول يبدأ برصيد صفر في مستودعين. لا يُحفظ ولا يغيّر طريقة التقييم. يتم التحويل قبل الصرف ويُرد آخر ما صُرف أولًا بتكلفته الأصلية. تُقرّب النتائج إلى ثلاث منازل بالريال العُماني.',
                    'A simulation starting with two empty warehouses. Nothing is saved and valuation settings stay unchanged. Transfer precedes issue. Returns restore the last units issued first at their original costs. Results are rounded to three decimals in OMR.',
                )}
            </p>
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
                {(Object.keys(labels) as (keyof Scenario)[]).map((key) => (
                    <label key={key} className="grid gap-2 text-sm">
                        {labels[key]}
                        <input
                            data-trial={key}
                            dir="ltr"
                            inputMode="decimal"
                            maxLength={13}
                            className={fieldClass}
                            value={data[key]}
                            onChange={(e) => set({ ...data, [key]: e.target.value })}
                        />
                    </label>
                ))}
            </div>
            {result ? (
                <div className="mt-4 text-sm" aria-live="polite">
                    <p>
                        {t('الرصيد النهائي في أ', 'Closing units in A')} {result.remainingA} · {t('في ب', 'in B')}{' '}
                        {result.remainingB}
                    </p>
                    <div className="mt-3 overflow-x-auto">
                        <table className="w-full whitespace-nowrap text-start">
                            <thead>
                                <tr>
                                    {[
                                        t('الطريقة', 'Method'),
                                        t('تكلفة الصرف', 'Issue cost'),
                                        t('قيمة الرد', 'Return value'),
                                        t('قيمة المخزون المتبقي', 'Closing value'),
                                        t('فرق تكلفة الشراء', 'Purchase variance'),
                                    ].map((label) => (
                                        <th scope="col" className={thClass} key={label}>
                                            {label}
                                        </th>
                                    ))}
                                </tr>
                            </thead>
                            <tbody>
                                {result.rows.map((row, i) => (
                                    <tr key={methods[i]}>
                                        <th scope="row" className={thClass}>
                                            {methods[i]}
                                        </th>
                                        {row.map((amount, j) => (
                                            <td dir="ltr" className={tdClass} key={j}>
                                                {amount}
                                            </td>
                                        ))}
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                </div>
            ) : (
                <p className="mt-4 text-sm text-red-700" role="alert">
                    {t(
                        'تحقق من الرصيد والكميات الصحيحة وتكلفة الوحدة. لا يتجاوز التحويل رصيد ب ولا الصرف رصيد أ ولا الرد كمية الصرف.',
                        'Use whole units and valid prices. The transfer cannot exceed stock in B, the issue cannot exceed stock in A and the return cannot exceed the issue.',
                    )}
                </p>
            )}
            <p className="mt-4 text-xs leading-6 text-muted">
                {t(
                    'يتطلب تغيير طريقة التقييم اعتماد المالية وتاريخ قطع ومطابقة أرصدة الافتتاح وطبقاتها أو تكلفتها المعيارية.',
                    'Changing the valuation method requires finance approval, a cutover date and reconciled opening balances with cost layers or standard costs.',
                )}
            </p>
        </details>
    );
}
