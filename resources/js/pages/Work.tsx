import { PolicyForm, type PolicyAdmin } from '../components/erp/SalesPolicy';
import PageHeader from '../components/erp/PageHeader';
import { Form, Head, Link, usePage } from '@inertiajs/react';
import { useState } from 'react';
import PublicLayout from '../layouts/PublicLayout';
import { useLocale } from '../i18n';
import { cardClass, fieldClass } from '../components/erp/styles';
import { primaryButton } from '../components/public/buttons';

type Choices = [number, string][];
type Props = {
    scoped: boolean;
    admin:
        | (PolicyAdmin & {
              members: Choices;
              assignments: [number, number][];
              warehouses: Choices;
              limits: [string, string][];
              branches: Choices;
              branch_reviews: [number, string, string][];
          })
        | null;
    orders: [string, number, string, string, number][];
    stock: [string, string, string, number, number][];
    counts: [number, string, string, number, number][];
    journals: Choices;
    due: [number, string, string, number][];
};
const panel = `${cardClass} space-y-4 p-6 text-sm`;
export default function Work({ admin, scoped, orders, stock, counts, due, journals }: Props) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const [uid, setUid] = useState(admin?.members[0]?.[0]);
    const [kind, setKind] = useState('sale');
    const [branch, setBranch] = useState(admin?.branches[0]?.[0]);
    const [branchKind, setBranchKind] = useState('sale');
    const { errors } = usePage().props;
    const title = t('الموافقات والتنبيهات', 'Approvals and alerts');
    const types: Record<string, string> = {
        sale: t('بيع', 'Sale'),
        purchase: t('شراء', 'Purchase'),
        journal: t('قيد', 'Journal'),
        count: t('جرد', 'Count'),
    };
    const states: Record<string, string> = {
        draft: t('بانتظار الاعتماد', 'Pending approval'),
        confirmed: t('بانتظار التسليم', 'Pending delivery'),
        ordered: t('بانتظار الاستلام', 'Pending receipt'),
        cancelled: t('ملغى', 'Cancelled'),
    };
    const reason = (
        <label className="block">
            {t('سبب التغيير', 'Reason for change')}
            <input name="reason" className={fieldClass} required />
        </label>
    );
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <div className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader backHref="/dashboard" backLabel={t('لوحة التحكم', 'Dashboard')} title={title} />
                {scoped && (
                    <p>
                        {t(
                            'عرض مقيد بمستودعاتك. لا تظهر المستندات المشتركة مع مستودعات أخرى.',
                            'Restricted to your warehouses. Mixed-scope documents are hidden.',
                        )}
                    </p>
                )}
                {Object.values(errors).map((v, i) => (
                    <p key={i} role="alert" className="text-red-700">
                        {String(v)}
                    </p>
                ))}
                <section className={panel}>
                    <h2 className="text-lg font-semibold">
                        {t('الطلبات والجرد والقيود', 'Orders, counts and journals')}
                    </h2>
                    {orders.map(([side, id, no, state, qty]) => (
                        <p key={`${side}:${id}`}>
                            {types[side]} ·{' '}
                            {scoped ? (
                                no
                            ) : (
                                <Link className="underline" href={`/${side === 'sale' ? 'sales' : 'purchases'}/${id}`}>
                                    {no}
                                </Link>
                            )}{' '}
                            · {states[state]} · {t('الكمية المتبقية', 'Remaining quantity')}: {qty}
                        </p>
                    ))}
                    {counts.map(([id, item, wh, from, to]) => (
                        <p key={id}>
                            {types.count} #{id} · {wh} · {item} · {from} → {to}
                        </p>
                    ))}
                    {journals.map(([id, label]) => (
                        <Link key={id} href={`/accounting/entries/${id}`} className="block underline">
                            {types.journal} #{id} · {label}
                        </Link>
                    ))}
                    {!orders.length && !counts.length && !journals.length && (
                        <p>{t('لا توجد مستندات معلّقة.', 'No pending documents.')}</p>
                    )}
                </section>
                <section className={panel}>
                    <h2 className="text-lg font-semibold">
                        {t('الاستحقاق وإعادة الطلب', 'Due dates and reorder levels')}
                    </h2>
                    {due.map(([id, name, total, days]) => (
                        <p key={id}>
                            #{id} · {name} · {total} OMR · {days} {t('يوم تأخير', 'days overdue')}
                        </p>
                    ))}
                    {!due.length && !stock.some(([, , , qty, min]) => scoped || qty <= min) && (
                        <p>{t('لا توجد تنبيهات حاليًا.', 'No current alerts.')}</p>
                    )}
                    {stock
                        .filter(([, , , qty, min]) => scoped || qty <= min)
                        .map(([item, wh, tag, qty, min], i) => (
                            <p key={i}>
                                {wh} · {item} {tag} · {qty} {qty <= min && t('بلغ حد الطلب', 'Reorder')}
                            </p>
                        ))}
                </section>
                {admin && (
                    <>
                        <PolicyForm admin={admin} />
                        <Form action="/admin/controls" method="post" className={panel}>
                            <h2 className="text-lg font-semibold">
                                {t('منع اعتماد المنشئ عند بلوغ الحد', 'Require a different approver at the threshold')}
                            </h2>
                            <select
                                className={fieldClass}
                                name="kind"
                                value={kind}
                                onChange={(e) => setKind(e.target.value)}
                            >
                                {Object.entries(types).map(([key, label]) => (
                                    <option key={key} value={key}>
                                        {label}
                                    </option>
                                ))}
                            </select>
                            <label className="block">
                                {t('المبلغ بالريال، اتركه فارغًا لتعطيل الحد', 'Amount in OMR, blank to disable')}
                                <input
                                    key={kind}
                                    className={fieldClass}
                                    name="threshold"
                                    type="number"
                                    step="0.001"
                                    min={0}
                                    defaultValue={admin.limits.find(([k]) => k === kind)?.[1] ?? ''}
                                />
                            </label>
                            {reason}
                            <button className={primaryButton}>{t('حفظ الحد', 'Save threshold')}</button>
                        </Form>
                        {admin.branches.length > 0 && (
                            <Form action="/admin/controls" method="post" className={panel}>
                                <h2 className="text-lg font-semibold">
                                    {t('مراجعة مستقلة لأوامر الفرع', 'Independent branch review')}
                                </h2>
                                <p className="text-muted">
                                    {t(
                                        'إذا شمل الأمر أي مستودع للفرع وبلغ إجمالي الأمر الحد، يلزم مراجع غير المنشئ والمعتمد. يسري الحد الأقل عند تعدد الفروع وتبقى ضوابط الشركة سارية.',
                                        'An order involving this branch needs a reviewer separate from its creator and approver when the order total reaches the threshold. The lowest applicable threshold applies. Company controls remain in force.',
                                    )}
                                </p>
                                <div className="grid gap-4 sm:grid-cols-2">
                                    <label>
                                        {t('الفرع', 'Branch')}
                                        <select
                                            name="branch_id"
                                            className={fieldClass}
                                            value={branch}
                                            onChange={(e) => setBranch(Number(e.target.value))}
                                        >
                                            {admin.branches.map(([id, name]) => (
                                                <option key={id} value={id}>
                                                    {name}
                                                </option>
                                            ))}
                                        </select>
                                    </label>
                                    <label>
                                        {t('نوع الأمر', 'Order type')}
                                        <select
                                            name="kind"
                                            className={fieldClass}
                                            value={branchKind}
                                            onChange={(e) => setBranchKind(e.target.value)}
                                        >
                                            {['sale', 'purchase'].map((value) => (
                                                <option key={value} value={value}>
                                                    {types[value]}
                                                </option>
                                            ))}
                                        </select>
                                    </label>
                                </div>
                                <label className="block">
                                    {t(
                                        'حد الفرع بالريال، صفر لكل الأوامر وفارغ لإزالة التخصيص',
                                        'Threshold in OMR, zero for all orders or blank to remove',
                                    )}
                                    <input
                                        key={branchKind + branch}
                                        name="threshold"
                                        className={fieldClass}
                                        type="number"
                                        step="0.001"
                                        min={0}
                                        defaultValue={
                                            admin.branch_reviews.find(
                                                ([id, k]) => id === branch && k === branchKind,
                                            )?.[2] ?? ''
                                        }
                                    />
                                </label>
                                {reason}
                                <button className={primaryButton}>{t('حفظ مراجعة الفرع', 'Save branch review')}</button>
                            </Form>
                        )}
                        {admin.members.length > 0 && (
                            <Form action="/admin/controls" method="post" className={panel}>
                                <input type="hidden" name="kind" value="scope" />
                                <h2 className="text-lg font-semibold">
                                    {t('نطاق الفروع والمستودعات', 'Branch and warehouse scope')}
                                </h2>
                                <p>
                                    {t(
                                        'اختيار مستودعات يقيّد المستخدم بشاشة المتابعة للقراءة فقط. إلغاء جميع الخيارات يعيد صلاحيات الدور كاملة.',
                                        'Selecting locations limits this user to the read-only work list. Clearing all restores full role access.',
                                    )}
                                </p>
                                <select
                                    name="user_id"
                                    className={fieldClass}
                                    value={uid}
                                    onChange={(e) => setUid(Number(e.target.value))}
                                >
                                    {admin.members.map(([id, name]) => (
                                        <option key={id} value={id}>
                                            #{id} · {name}
                                        </option>
                                    ))}
                                </select>
                                {admin.warehouses.map(([id, name]) => (
                                    <label key={`${uid}:${id}`} className="flex gap-2">
                                        <input
                                            type="checkbox"
                                            name="warehouses[]"
                                            value={id}
                                            defaultChecked={admin.assignments.some(([u, w]) => u === uid && w === id)}
                                        />
                                        {name}
                                    </label>
                                ))}
                                {reason}
                                <button className={primaryButton}>{t('حفظ النطاق', 'Save scope')}</button>
                            </Form>
                        )}
                    </>
                )}
            </div>
        </PublicLayout>
    );
}
