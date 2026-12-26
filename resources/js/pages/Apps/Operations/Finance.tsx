import Decimal from 'decimal.js';
import { useState } from 'react';
import { formatDate } from '../../../lib/format';
import { fieldClass } from '../../../components/erp/styles';
import { Actions, Editor, RecordCard, Workspace, amount, date, text, units, useLabels } from './Workspace';

export interface Asset {
    id: number;
    code: string;
    name: string;
    acquired: string;
    cost: string;
    months: number;
    monthly: string;
    state: 'active' | 'maintenance' | 'retired';
}
export function Assets({ rows, today }: { rows: Asset[]; today: string }) {
    const { t, locale, money } = useLabels();
    const states = {
        active: t('في الخدمة', 'Active'),
        maintenance: t('في الصيانة', 'Maintenance'),
        retired: t('مستبعد', 'Retired'),
    };
    return (
        <Workspace
            path="assets"
            rows={rows}
            title={t('الأصول الثابتة', 'Fixed assets')}
            description={t(
                'تقدير القسط الشهري بطريقة القسط الثابت بافتراض قيمة متبقية صفرية. لا يُرحّل قيد إهلاك.',
                'Straight-line monthly estimate with zero residual value. No depreciation entries are posted.',
            )}
            create={t('تسجيل أصل', 'Register asset')}
            fields={[
                text('code', t('رمز الأصل', 'Asset code'), 40),
                text('name', t('اسم الأصل', 'Asset name')),
                date('acquired', t('تاريخ الاقتناء', 'Acquisition date'), today),
                amount('cost', t('التكلفة (ر.ع.)', 'Cost (OMR)'), 0.001),
                units('months', t('العمر بالأشهر', 'Life in months'), 1, 1200),
            ]}
            stats={[
                [states.active, rows.filter((x) => x.state === 'active').length],
                [states.maintenance, rows.filter((x) => x.state === 'maintenance').length],
                [
                    t('تكلفة الأصول غير المستبعدة', 'Cost excluding retired assets'),
                    money(
                        rows.reduce((v, x) => (x.state === 'retired' ? v : v.plus(x.cost)), new Decimal(0)).toFixed(3),
                    ),
                ],
            ]}
            search={(r) => [r.code, r.name, states[r.state]].join(' ')}
        >
            {(r, edit) => (
                <RecordCard
                    title={r.code + ' · ' + r.name}
                    tag={states[r.state]}
                    details={[
                        [t('الاقتناء', 'Acquired'), formatDate(r.acquired, locale)],
                        [t('التكلفة', 'Cost'), money(r.cost)],
                        [t('العمر بالأشهر', 'Months'), r.months],
                        [t('قسط شهري تقديري', 'Estimated monthly charge'), money(r.monthly)],
                    ]}
                >
                    {edit && r.state !== 'retired' && (
                        <Actions>
                            <Editor
                                path="assets"
                                values={{ id: r.id, state: r.state === 'active' ? 'maintenance' : 'active' }}
                                submit={
                                    r.state === 'active'
                                        ? t('نقل للصيانة', 'Send to maintenance')
                                        : t('إعادة للخدمة', 'Return to service')
                                }
                            />
                            <details>
                                <summary className="cursor-pointer text-sm text-body">
                                    {t('استبعاد الأصل', 'Retire asset')}
                                </summary>
                                <Editor
                                    path="assets"
                                    values={{ id: r.id, state: 'retired' }}
                                    submit={t('تأكيد الاستبعاد النهائي', 'Confirm retirement')}
                                />
                            </details>
                        </Actions>
                    )}
                </RecordCard>
            )}
        </Workspace>
    );
}

export interface Rate {
    id: number;
    currency: string;
    rate: string;
    effective: string;
}
function Conversion({ row }: { row: Rate }) {
    const { t, money } = useLabels();
    const [input, setInput] = useState('1');
    const valid = /^\d{1,12}(\.\d{1,3})?$/.test(input);
    return (
        <div className="flex flex-wrap items-end gap-4 border-t border-divider pt-4">
            <label className="grid gap-2 text-sm">
                {t('المبلغ بعملة', 'Amount in')} {row.currency}
                <input
                    type="number"
                    className={fieldClass}
                    dir="ltr"
                    step="0.001"
                    min="0"
                    max="999999999999.999"
                    value={input}
                    onChange={(e) => setInput(e.target.value)}
                />
            </label>
            <output className="mb-2 text-lg font-semibold tabular-nums">
                {valid
                    ? money(new Decimal(input).mul(row.rate).toFixed(3))
                    : t('أدخل مبلغًا صالحًا', 'Enter a valid amount')}
            </output>
        </div>
    );
}
export function Currencies({ rows, today }: { rows: Rate[]; today: string }) {
    const { t, locale } = useLabels();
    const current = new Map<string, number>();
    for (const r of rows) if (r.effective <= today && !current.has(r.currency)) current.set(r.currency, r.id);
    return (
        <Workspace
            path="currencies"
            rows={rows}
            title={t('العملات', 'Currencies')}
            description={t(
                'سعر الوحدة الأجنبية بالريال العُماني. الحاسبة للمقارنة فقط ولا تغيّر الفواتير أو القيود.',
                'OMR per foreign unit. The calculator does not change invoices or journal entries.',
            )}
            create={t('إضافة سعر صرف', 'Add rate')}
            fields={[
                { ...text('currency', t('رمز العملة', 'Currency code'), 3), placeholder: 'USD' },
                date('effective', t('تاريخ السريان', 'Effective date'), today),
                {
                    ...amount('rate', t('ريال لكل وحدة', 'OMR per unit'), 0.00000001),
                    step: '0.00000001',
                    max: 999999999,
                },
            ]}
            stats={[
                [t('العملة الأساسية', 'Base currency'), 'OMR'],
                [t('عملات بسعر سارٍ', 'Currencies with a current rate'), current.size],
                [t('إجمالي الأسعار', 'Rate history'), rows.length],
            ]}
            search={(r) => r.currency + ' ' + r.effective}
        >
            {(r) => (
                <RecordCard
                    title={r.currency}
                    tag={
                        current.get(r.currency) === r.id
                            ? t('سارٍ', 'Current')
                            : r.effective > today
                              ? t('مستقبلي', 'Future')
                              : t('سابق', 'Historical')
                    }
                    details={[
                        [t('تاريخ السريان', 'Effective date'), formatDate(r.effective, locale)],
                        [t('ريال لكل وحدة', 'OMR per unit'), <bdi>{r.rate}</bdi>],
                    ]}
                >
                    <Conversion row={r} />
                </RecordCard>
            )}
        </Workspace>
    );
}
