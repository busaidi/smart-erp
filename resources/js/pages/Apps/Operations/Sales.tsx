import { usePage } from '@inertiajs/react';
import Decimal from 'decimal.js';
import { formatDate } from '../../../lib/format';
import type { SharedProps } from '../../../types';
import { Actions, Editor, RecordCard, Workspace, amount, text, useLabels } from './Workspace';

export interface Shift {
    id: number;
    register: string;
    cashier_id: number;
    cashier: string;
    opened: string;
    opening: string;
    expected: string;
    counted: string | null;
    difference: string | null;
    receipts: { reference: string; amount: string }[];
}
export function Pos({ rows }: { rows: Shift[] }) {
    const { t, locale, money } = useLabels();
    const user = usePage<SharedProps>().props.auth.user;
    const active = rows.filter((r) => r.counted === null);
    const expected = active.reduce((sum, r) => sum.plus(r.expected), new Decimal(0));
    return (
        <Workspace
            path="pos"
            title={t('نقاط البيع', 'Point of sale')}
            description={t(
                'سجّل الإيصالات النقدية وطابق الصندوق عند الإقفال. لا تُصدر هذه الوردية فاتورة ولا تخصم مخزونًا.',
                'Record cash receipts and reconcile the drawer at closing. No invoices or inventory movements are generated.',
            )}
            rows={rows}
            create={t('فتح وردية', 'Open shift')}
            fields={[
                text('register', t('اسم الصندوق', 'Register'), 80),
                amount('opening', t('رصيد الافتتاح (ر.ع.)', 'Opening cash (OMR)')),
            ]}
            stats={[
                [t('ورديات مفتوحة', 'Open shifts'), active.length],
                [t('المتوقع في الصناديق المفتوحة', 'Expected in open drawers'), money(expected.toFixed(3))],
                [t('ورديات مغلقة', 'Closed shifts'), rows.length - active.length],
            ]}
            search={(r) => [r.register, r.cashier, ...r.receipts.map((x) => x.reference)].join(' ')}
        >
            {(r, edit) => (
                <RecordCard
                    title={r.register + ' #' + r.id}
                    tag={r.counted === null ? t('مفتوحة', 'Open') : t('مغلقة', 'Closed')}
                    details={[
                        [t('الكاشير', 'Cashier'), r.cashier],
                        [t('تاريخ الفتح', 'Opened'), formatDate(r.opened, locale)],
                        [t('الافتتاح', 'Opening'), money(r.opening)],
                        [t('المتوقع', 'Expected'), money(r.expected)],
                        [t('المعدود', 'Counted'), r.counted === null ? '—' : money(r.counted)],
                        [t('الفرق', 'Difference'), r.difference === null ? '—' : money(r.difference)],
                    ]}
                >
                    <details>
                        <summary className="cursor-pointer text-sm text-body">
                            {t('الإيصالات', 'Receipts')} ({r.receipts.length})
                        </summary>
                        {r.receipts.map((x) => (
                            <div key={x.reference} className="mt-2 flex justify-between gap-3 text-sm">
                                <bdi>{x.reference}</bdi>
                                {money(x.amount)}
                            </div>
                        ))}
                    </details>
                    {edit && r.counted === null && (user?.id === r.cashier_id || user?.role === 'admin') && (
                        <>
                            <Actions>
                                <Editor
                                    path="pos"
                                    values={{ id: r.id, action: 'receipt' }}
                                    fields={[
                                        text('reference', t('مرجع الإيصال', 'Receipt reference'), 80),
                                        amount('amount', t('المقبوض (ر.ع.)', 'Cash received (OMR)'), 0.001),
                                    ]}
                                    submit={t('إضافة إيصال', 'Add receipt')}
                                />
                            </Actions>
                            <details>
                                <summary className="cursor-pointer text-sm font-medium">
                                    {t('مطابقة وإقفال الوردية', 'Reconcile and close shift')}
                                </summary>
                                <div className="mt-3">
                                    <Editor
                                        path="pos"
                                        values={{ id: r.id, action: 'close' }}
                                        fields={[amount('amount', t('النقد المعدود (ر.ع.)', 'Counted cash (OMR)'))]}
                                        submit={t('تأكيد الإقفال النهائي', 'Confirm final closing')}
                                    />
                                </div>
                            </details>
                        </>
                    )}
                </RecordCard>
            )}
        </Workspace>
    );
}

export interface Opportunity {
    id: number;
    customer: string;
    contact: string;
    owner_name: string;
    expected: string;
    stage: 'lead' | 'qualified' | 'won' | 'lost';
}
export function Crm({ rows }: { rows: Opportunity[] }) {
    const { t, money } = useLabels();
    const stages = {
        lead: t('عميل محتمل', 'Lead'),
        qualified: t('مؤهلة', 'Qualified'),
        won: t('ناجحة', 'Won'),
        lost: t('مفقودة', 'Lost'),
    };
    const active = rows.filter((r) => r.stage === 'lead' || r.stage === 'qualified');
    return (
        <Workspace
            path="crm"
            rows={rows}
            title={t('إدارة الفرص', 'CRM')}
            description={t(
                'تابع العميل مع المندوب من أول تواصل حتى إغلاق الفرصة.',
                'Track prospects from first contact to a final sales outcome.',
            )}
            create={t('إضافة فرصة', 'Add opportunity')}
            fields={[
                text('customer', t('العميل المحتمل', 'Prospect')),
                text('contact', t('وسيلة التواصل', 'Contact details')),
                text('owner_name', t('المندوب', 'Sales rep')),
                amount('expected', t('القيمة المتوقعة (ر.ع.)', 'Expected value (OMR)')),
            ]}
            stats={[
                [t('فرص مفتوحة', 'Open opportunities'), active.length],
                [
                    t('قيمة الفرص المفتوحة', 'Open pipeline'),
                    money(active.reduce((sum, r) => sum.plus(r.expected), new Decimal(0)).toFixed(3)),
                ],
                [t('فرص ناجحة', 'Won'), rows.filter((r) => r.stage === 'won').length],
            ]}
            search={(r) => [r.customer, r.owner_name, r.contact, stages[r.stage]].join(' ')}
        >
            {(r, edit) => (
                <RecordCard
                    title={r.customer}
                    tag={stages[r.stage]}
                    details={[
                        [t('التواصل', 'Contact'), <bdi>{r.contact}</bdi>],
                        [t('المندوب', 'Sales rep'), r.owner_name],
                        [t('القيمة المتوقعة', 'Expected value'), money(r.expected)],
                    ]}
                >
                    {edit && (r.stage === 'lead' || r.stage === 'qualified') && (
                        <Actions>
                            {r.stage === 'lead' ? (
                                <Editor
                                    path="crm"
                                    values={{ id: r.id, stage: 'qualified' }}
                                    submit={t('تأهيل الفرصة', 'Qualify')}
                                />
                            ) : (
                                <Editor
                                    path="crm"
                                    values={{ id: r.id, stage: 'won' }}
                                    submit={t('إغلاق بنجاح', 'Mark won')}
                                />
                            )}
                            <Editor
                                path="crm"
                                values={{ id: r.id, stage: 'lost' }}
                                submit={t('إغلاق كفرصة مفقودة', 'Mark lost')}
                            />
                        </Actions>
                    )}
                </RecordCard>
            )}
        </Workspace>
    );
}
