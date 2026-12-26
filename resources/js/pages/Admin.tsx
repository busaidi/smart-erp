import { Head, Link, router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';
import PageHeader from '../components/erp/PageHeader';
import { cardClass, fieldClass, thClass, tdClass } from '../components/erp/styles';
import { primaryButton, secondaryButton } from '../components/public/buttons';
import StatusBanner from '../components/StatusBanner';
import PublicLayout from '../layouts/PublicLayout';
import { useLocale } from '../i18n';
import type { SharedProps, User as AppUser } from '../types';

type User = Pick<AppUser, 'id' | 'email' | 'name' | 'role' | 'disabled'>;

type Role = { id: number; code: string; name: string; permissions: string };
type EventRow = { id: number; actor: string; action: string; target: string; details: string; created_at: string };
type Props = {
    users: User[];
    roles: Role[];
    memberships: Record<number, string[]>;
    events: EventRow[];
    available: string[];
    page: number;
    log: number;
    search: string;
    more: boolean;
    more_events: boolean;
};
const modules = [
    'entities',
    'sales',
    'purchases',
    'inventory',
    'accounting',
    'employees',
    'reports',
    'pos',
    'crm',
    'assets',
    'projects',
    'manufacturing',
    'currencies',
];
const actions = [
    'view',
    'create',
    'update',
    'delete',
    'approve',
    'payroll',
    'costs',
    'periods',
    'taxes',
    'tax_override',
    'prepare_vat',
    'review_vat',
    'close_vat',
    'reopen_vat',
];
const builtIn = ['admin', 'accounting', 'hr', 'inventory', 'sales', 'purchases'];
const labelClass = 'flex flex-col gap-2 text-sm font-medium';
const checkClass = 'size-4 accent-ink';
const chip = 'inline-flex rounded-lg bg-soft px-3 py-1.5 text-xs font-medium text-body';
const toggle = (values: string[], key: string) =>
    values.includes(key) ? values.filter((v) => v !== key) : [...values, key];

export default function Admin({
    users,
    roles,
    memberships,
    events,
    available,
    page,
    log,
    search,
    more,
    more_events,
}: Props) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const title = t('المستخدمون والصلاحيات', 'Users & permissions');
    const tabs = [
        t('المستخدمون', 'Users'),
        t('الأدوار والصلاحيات', 'Roles & permissions'),
        t('سجل النشاط', 'Activity log'),
    ];
    const [tab, setTab] = useState(log > 1 ? 2 : 0);
    const [editing, setEditing] = useState<number | null>(null);
    const [query, setQuery] = useState(search);
    const { errors, auth } = usePage<SharedProps>().props;
    const names = ar
        ? [
              'الجهات',
              'المبيعات',
              'المشتريات',
              'المخزون',
              'المحاسبة',
              'الموظفون',
              'التقارير الشاملة',
              'نقاط البيع',
              'إدارة الفرص',
              'الأصول الثابتة',
              'المشاريع',
              'التصنيع',
              'العملات',
          ]
        : [
              'Entities',
              'Sales',
              'Purchases',
              'Inventory',
              'Accounting',
              'Employees',
              'Combined reports',
              'Point of sale',
              'CRM',
              'Fixed assets',
              'Projects',
              'Manufacturing',
              'Currencies',
          ];
    const verbs = ar
        ? [
              'عرض',
              'إضافة',
              'تعديل',
              'حذف',
              'اعتماد',
              'الرواتب',
              'تقييم المخزون',
              'إقفال الفترات وفتحها',
              'تعريف الضرائب',
              'تعديل ضريبة السطر',
              'إعداد الإقرار',
              'إرجاع الإقرار للتصحيح',
              'إقفال الإقرار',
              'إعادة فتح الإقرار',
          ]
        : [
              'View',
              'Create',
              'Edit',
              'Delete',
              'Approve',
              'Payroll',
              'Inventory valuation',
              'Close and reopen periods',
              'Manage taxes',
              'Override line taxes',
              'Prepare VAT',
              'Return VAT for corrections',
              'Close VAT',
              'Reopen VAT',
          ];
    const labels: Record<string, string> = {
        'user.created': t('إضافة مستخدم', 'User created'),
        'profile.updated': t('تعديل الملف الشخصي', 'Profile updated'),
        'user.updated': t('تعديل مستخدم', 'User updated'),
        'user.roles': t('تغيير الأدوار', 'Roles changed'),
        'role.created': t('إضافة دور', 'Role created'),
        'sales.status': t('تغيير حالة أمر بيع', 'Sales order status changed'),
        'warehouse.created': t('إضافة مستودع', 'Warehouse created'),
        'change.requested': t('طلب تغيير', 'Change requested'),
        'document.created': t('إنشاء مستند', 'Document created'),
        'security.changed': t('تغيير أمان الحساب', 'Account security changed'),
        'login.success': t('تسجيل دخول', 'Signed in'),
        'login.denied': t('رفض تسجيل الدخول', 'Sign-in denied'),
        logout: t('تسجيل خروج', 'Signed out'),
        'controls.updated': t('تعديل الضوابط', 'Controls changed'),
        'report.export': t('تجهيز تصدير تقرير', 'Report export prepared'),
        'payroll.changed': t('تحديث شؤون الموظفين', 'Employment or payroll updated'),
        'trade.created': t('فاتورة أو ردّ', 'Invoice or return'),
        'proposal.created': t('تسجيل عرض أو طلب', 'Proposal recorded'),
        'sale.price': t('تغيير سعر بيع', 'Sale price changed'),
        'treasury.review': t('مطابقة أو عكس', 'Match or reversal'),
        'voucher.posted': t('ترحيل سند', 'Voucher posted'),
        'voucher.allocated': t('تخصيص سند', 'Voucher allocated'),
        'journal.posted': t('ترحيل قيد', 'Journal posted'),
        'period.changed': t('تغيير إقفال فترة', 'Period status changed'),
        'company.updated': t('تعديل إعدادات الشركة', 'Company settings updated'),
        'branch.created': t('إضافة فرع', 'Branch created'),
        'mapping.updated': t('تغيير حساب افتراضي', 'Default account changed'),
        'purchases.status': t('تغيير حالة أمر شراء', 'Purchase order status changed'),
        number: t('رقم المستند', 'Document number'),
        'role.updated': t('تعديل دور', 'Role updated'),
        'role.deleted': t('حذف دور', 'Role deleted'),
        before: t('قبل', 'Before'),
        after: t('بعد', 'After'),
        name: t('الاسم', 'Name'),
        roles: t('الأدوار', 'Roles'),
        email: t('البريد الإلكتروني', 'Email'),
        disabled: t('معطّل', 'Disabled'),
        permissions: t('الصلاحيات', 'Permissions'),
    };
    const user = useForm({
        name: '',
        email: '',
        password: '',
        password_confirmation: '',
        disabled: false,
        roles: [] as string[],
    });
    const role = useForm({ name: '', code: '', permissions: [] as string[] });
    const codes = (u: User) => (u.role === 'pending' ? [] : [u.role, ...(memberships[u.id] ?? [])]);
    const roleName = (code: string) => roles.find((r) => r.code === code)?.name ?? code;
    const openUser = (u?: User) => {
        user.setData({
            name: u?.name ?? '',
            email: u?.email ?? '',
            password: '',
            password_confirmation: '',
            disabled: u?.disabled ?? false,
            roles: u ? codes(u) : [],
        });
        setEditing(u?.id ?? 0);
    };
    const openRole = (r?: Role) => {
        role.setData({
            name: r?.name ?? '',
            code: r?.code ?? '',
            permissions: r?.permissions.split(',').filter(Boolean) ?? [],
        });
        setEditing(r?.id ?? 0);
    };
    const close = () => {
        user.reset();
        role.reset();
        setEditing(null);
    };
    const saveUser = () => {
        if (editing) {
            user.transform(({ name, email, roles, disabled }) => ({ name, email, roles, disabled }));
            user.put(`/admin/users/${editing}`, { onSuccess: close });
        } else {
            user.transform((data) => data);
            user.post('/admin/users', { onSuccess: close });
        }
    };
    const saveRole = () =>
        editing
            ? role.put(`/admin/roles/${editing}`, { onSuccess: close })
            : role.post('/admin/roles', { onSuccess: close });
    const changeGrant = (module: string, action: string) => {
        const key = `${module}.${action}`;
        const view = `${module}.view`;
        const list = role.data.permissions;
        if (action === 'view' && list.includes(view))
            role.setData(
                'permissions',
                list.filter((p) => !p.startsWith(`${module}.`)),
            );
        else role.setData('permissions', Array.from(new Set([...toggle(list, key), view])));
    };
    const submit = (busy: boolean) => (
        <div className="flex gap-3 border-t border-line pt-5">
            <button className={primaryButton} type="submit" disabled={busy}>
                {t('حفظ التغييرات', 'Save changes')}
            </button>
            <button type="button" className={secondaryButton} disabled={busy} onClick={close}>
                {t('إلغاء', 'Cancel')}
            </button>
        </div>
    );
    const go = (n: number) =>
        router.get('/admin', tab === 2 ? { log: n } : { page: n, search: query }, {
            preserveState: true,
            preserveScroll: true,
        });
    const current = tab === 2 ? log : page;
    const next = tab === 2 ? more_events : more;
    const details = (value: unknown): React.ReactNode => {
        if (Array.isArray(value)) return value.join('، ') || '—';
        if (value && typeof value === 'object')
            return (
                <dl className="space-y-1 ps-2">
                    {Object.entries(value).map(([key, v]) => (
                        <div key={key}>
                            <dt className="inline font-medium">{labels[key] ?? key}: </dt>
                            <dd className="inline break-words">{details(v)}</dd>
                        </div>
                    ))}
                </dl>
            );
        return typeof value === 'boolean'
            ? value
                ? t('نعم', 'Yes')
                : t('لا', 'No')
            : typeof value === 'number'
              ? value
              : typeof value === 'string' && value
                ? value
                : '—';
    };
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <section className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader
                    backHref="/dashboard"
                    backLabel={t('لوحة التحكم', 'Dashboard')}
                    eyebrow={t('إدارة النظام', 'Administration')}
                    title={title}
                    description={t(
                        'عيّن أدوار الفريق وراجع الصلاحيات وتاريخ التغييرات.',
                        'Assign team roles and review access changes.',
                    )}
                    action={
                        editing === null &&
                        tab !== 2 && (
                            <button className={primaryButton} onClick={() => (tab === 0 ? openUser() : openRole())}>
                                {tab === 0 ? t('+ إضافة مستخدم', '+ Add user') : t('+ إنشاء دور', '+ New role')}
                            </button>
                        )
                    }
                />
                <nav className="flex flex-wrap gap-2">
                    <Link href="/admin/settings" className={secondaryButton}>
                        {t('إعدادات الشركة', 'Company settings')}
                    </Link>
                    {tabs.map((name, i) => (
                        <button
                            key={name}
                            disabled={user.processing || role.processing}
                            aria-pressed={tab === i}
                            className={tab === i ? primaryButton : secondaryButton}
                            onClick={() => {
                                close();
                                setTab(i);
                            }}
                        >
                            {name}
                        </button>
                    ))}
                </nav>
                <StatusBanner />
                {Object.entries(errors).map(([key, error]) => (
                    <p key={key} className="rounded-md bg-red-50 p-3 text-sm text-red-800" role="alert">
                        {error}
                    </p>
                ))}
                {editing !== null && tab === 0 && (
                    <form
                        className={`${cardClass} space-y-6 p-6`}
                        onSubmit={(e) => {
                            e.preventDefault();
                            saveUser();
                        }}
                    >
                        <h2 className="text-xl font-medium">
                            {editing ? t('تعديل المستخدم', 'Edit user') + ` #${editing}` : t('مستخدم جديد', 'New user')}
                        </h2>
                        <div className="grid gap-4 sm:grid-cols-2">
                            <label className={labelClass}>
                                {labels.name}
                                <input
                                    className={fieldClass}
                                    value={user.data.name}
                                    onChange={(e) => user.setData('name', e.target.value)}
                                    required
                                />
                            </label>
                            <label className={labelClass}>
                                {labels.email}
                                <input
                                    type="email"
                                    dir="ltr"
                                    className={fieldClass}
                                    value={user.data.email}
                                    onChange={(e) => user.setData('email', e.target.value)}
                                    required
                                />
                            </label>
                            {!editing &&
                                (['password', 'password_confirmation'] as const).map((key) => (
                                    <label key={key} className={labelClass}>
                                        {key === 'password'
                                            ? t('كلمة المرور', 'Password')
                                            : t('تأكيد كلمة المرور', 'Confirm password')}
                                        <input
                                            type="password"
                                            autoComplete="new-password"
                                            className={fieldClass}
                                            value={user.data[key]}
                                            onChange={(e) => user.setData(key, e.target.value)}
                                            required
                                        />
                                    </label>
                                ))}
                        </div>
                        <fieldset>
                            <legend className="font-medium">{labels.roles}</legend>
                            <p className="my-2 text-sm text-body">
                                {t(
                                    'يمكن اختيار عدة أدوار. تركها فارغة يعلّق الوصول. المدير يملك جميع الصلاحيات.',
                                    'Select multiple roles. No roles means pending. Administrators have full access.',
                                )}
                            </p>
                            <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                                {roles.map((r) => (
                                    <label
                                        key={r.id}
                                        className="flex items-center gap-3 rounded-md border border-line p-3 text-sm font-medium"
                                    >
                                        <input
                                            type="checkbox"
                                            className={checkClass}
                                            checked={user.data.roles.includes(r.code)}
                                            onChange={() => user.setData('roles', toggle(user.data.roles, r.code))}
                                        />
                                        {r.name}
                                        <small className="ms-auto text-muted">{r.code}</small>
                                    </label>
                                ))}
                            </div>
                        </fieldset>
                        {!!editing && (
                            <label className="flex items-center gap-3 font-medium text-red-800">
                                <input
                                    type="checkbox"
                                    className={checkClass}
                                    checked={user.data.disabled}
                                    onChange={(e) => user.setData('disabled', e.target.checked)}
                                />
                                {t('تعطيل الحساب ومنع الدخول', 'Disable account and block login')}
                            </label>
                        )}
                        {submit(user.processing)}
                    </form>
                )}
                {editing !== null && tab === 1 && (
                    <form
                        className={`${cardClass} space-y-5 p-6`}
                        onSubmit={(e) => {
                            e.preventDefault();
                            saveRole();
                        }}
                    >
                        <h2 className="text-xl font-medium">
                            {editing ? t('تعديل الدور', 'Edit role') : t('دور جديد', 'New role')}
                        </h2>
                        <div className="grid gap-4 sm:grid-cols-2">
                            <label className={labelClass}>
                                {t('اسم الدور', 'Role name')}
                                <input
                                    required
                                    className={fieldClass}
                                    value={role.data.name}
                                    onChange={(e) => role.setData('name', e.target.value)}
                                />
                            </label>
                            <label className={labelClass}>
                                {t('رمز ثابت بالإنجليزية', 'Permanent role code')}
                                <input
                                    required
                                    readOnly={!!editing}
                                    dir="ltr"
                                    placeholder="sales_lead"
                                    className={fieldClass}
                                    value={role.data.code}
                                    onChange={(e) => role.setData('code', e.target.value)}
                                />
                            </label>
                        </div>
                        <div className="overflow-x-auto">
                            <table className="w-full">
                                <thead>
                                    <tr>
                                        <th className={thClass}>{t('التطبيق', 'Module')}</th>
                                        {verbs.map((v) => (
                                            <th className="px-3 text-sm" key={v}>
                                                {v}
                                            </th>
                                        ))}
                                    </tr>
                                </thead>
                                <tbody>
                                    {modules.map((m, i) => (
                                        <tr key={m} className="border-t border-line">
                                            <th className="py-4 text-start text-sm">{names[i]}</th>
                                            {actions.map((a, j) => {
                                                const key = `${m}.${a}`;
                                                return (
                                                    <td key={a} className="text-center">
                                                        {available.includes(key) ? (
                                                            <input
                                                                className={checkClass}
                                                                type="checkbox"
                                                                aria-label={`${names[i]} ${verbs[j]}`}
                                                                checked={role.data.permissions.includes(key)}
                                                                onChange={() => changeGrant(m, a)}
                                                            />
                                                        ) : (
                                                            '—'
                                                        )}
                                                    </td>
                                                );
                                            })}
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                        <p className="text-sm leading-7 text-body">
                            {t(
                                'الاعتماد يشمل ترحيل القيود وتغيير حالة الطلبات وتسويات الجرد حسب الوحدة. تعديل المخزون يشمل الحركات والتحويلات. الرواتب وتقييم المخزون في التقرير الشامل يتطلبان صلاحيتين منفصلتين.',
                                'Approval covers journal posting, order status changes and count adjustments by module. Inventory editing includes movements and transfers. Payroll and inventory valuation require separate report permissions.',
                            )}
                        </p>
                        {submit(role.processing)}
                    </form>
                )}
                {editing === null && (
                    <section className={`${cardClass} overflow-hidden`}>
                        {tab === 0 && (
                            <div className="flex gap-2 p-5">
                                <input
                                    type="search"
                                    className={`${fieldClass} max-w-md`}
                                    placeholder={t('الاسم أو البريد الإلكتروني', 'Name or email')}
                                    value={query}
                                    onChange={(e) => setQuery(e.target.value)}
                                    onKeyDown={(e) => {
                                        if (e.key === 'Enter') go(1);
                                    }}
                                />
                                <button className={secondaryButton} onClick={() => go(1)}>
                                    {t('بحث', 'Search')}
                                </button>
                            </div>
                        )}
                        <div className="overflow-x-auto">
                            <table className="w-full text-start">
                                <thead className="bg-canvas">
                                    <tr>
                                        {(tab === 0
                                            ? [t('المستخدم', 'User'), labels.roles, t('الحالة', 'Status'), '']
                                            : tab === 1
                                              ? [t('الدور', 'Role'), labels.permissions, '']
                                              : [
                                                    t('التاريخ', 'Date'),
                                                    t('بواسطة', 'Actor'),
                                                    t('الإجراء', 'Action'),
                                                    t('الهدف', 'Target'),
                                                    t('التفاصيل', 'Details'),
                                                ]
                                        ).map((s) => (
                                            <th key={s} className={thClass}>
                                                {s}
                                            </th>
                                        ))}
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-line">
                                    {tab === 0 &&
                                        users.map((u) => (
                                            <tr key={u.id}>
                                                <td className={tdClass}>
                                                    <b>{u.name}</b>{' '}
                                                    <small>
                                                        #{u.id} {u.id === auth.user?.id ? t('(أنت)', '(you)') : ''}
                                                    </small>
                                                    <div className="text-xs text-muted">{u.email}</div>
                                                </td>
                                                <td className={tdClass}>
                                                    <div className="flex flex-wrap gap-1">
                                                        {codes(u).map((c) => (
                                                            <span key={c} className={chip}>
                                                                {roleName(c)}
                                                            </span>
                                                        ))}
                                                    </div>
                                                </td>
                                                <td className={tdClass}>
                                                    {u.disabled ? (
                                                        <span className="text-red-700">{labels.disabled}</span>
                                                    ) : u.role === 'pending' ? (
                                                        <span className="text-amber-800">
                                                            {t('بانتظار الاعتماد', 'Pending')}
                                                        </span>
                                                    ) : (
                                                        <span className="text-emerald-700">{t('نشط', 'Active')}</span>
                                                    )}
                                                </td>
                                                <td className={tdClass}>
                                                    <button className={secondaryButton} onClick={() => openUser(u)}>
                                                        {u.role === 'pending'
                                                            ? t('مراجعة', 'Review')
                                                            : t('تعديل', 'Edit')}
                                                    </button>
                                                </td>
                                            </tr>
                                        ))}
                                    {tab === 1 &&
                                        roles.map((r) => (
                                            <tr key={r.id}>
                                                <td className={tdClass}>
                                                    <b>{r.name}</b>
                                                    <div className="text-xs text-muted">{r.code}</div>
                                                </td>
                                                <td className={tdClass}>
                                                    {r.code === 'admin' ? (
                                                        t('جميع الصلاحيات', 'Full access')
                                                    ) : (
                                                        <div className="flex flex-wrap gap-1">
                                                            {modules.map((m, i) =>
                                                                r.permissions.split(',').includes(`${m}.view`) ? (
                                                                    <span key={m} className={chip}>
                                                                        {names[i]}
                                                                    </span>
                                                                ) : null,
                                                            )}
                                                        </div>
                                                    )}
                                                </td>
                                                <td className={tdClass}>
                                                    {r.code !== 'admin' && (
                                                        <div className="flex items-center gap-3">
                                                            <button
                                                                className={secondaryButton}
                                                                onClick={() => openRole(r)}
                                                            >
                                                                {t('تعديل', 'Edit')}
                                                            </button>
                                                            {!builtIn.includes(r.code) && (
                                                                <button
                                                                    className="font-medium text-red-700"
                                                                    onClick={() => {
                                                                        if (
                                                                            window.confirm(
                                                                                t(
                                                                                    'حذف هذا الدور؟',
                                                                                    'Delete this role?',
                                                                                ),
                                                                            )
                                                                        )
                                                                            router.delete(`/admin/roles/${r.id}`);
                                                                    }}
                                                                >
                                                                    {t('حذف', 'Delete')}
                                                                </button>
                                                            )}
                                                        </div>
                                                    )}
                                                </td>
                                            </tr>
                                        ))}
                                    {tab === 2 &&
                                        events.map((e) => (
                                            <tr key={e.id}>
                                                <td className={tdClass}>
                                                    {new Date(e.created_at).toLocaleString(ar ? 'ar-OM' : 'en-GB')}
                                                </td>
                                                <td className={tdClass}>{e.actor}</td>
                                                <td className={tdClass}>{labels[e.action] ?? e.action}</td>
                                                <td className={tdClass}>{e.target}</td>
                                                <td className={`${tdClass} max-w-sm`}>
                                                    <details>
                                                        <summary className="cursor-pointer font-medium text-ink">
                                                            {t('عرض', 'View')}
                                                        </summary>
                                                        {details(JSON.parse(e.details))}
                                                    </details>
                                                </td>
                                            </tr>
                                        ))}
                                </tbody>
                            </table>
                        </div>
                        {((tab === 0 && !users.length) || (tab === 2 && !events.length)) && (
                            <p className="p-8 text-center text-muted">{t('لا توجد نتائج', 'No results')}</p>
                        )}
                        {tab !== 1 && (current > 1 || next) && (
                            <nav className="flex items-center justify-center gap-4 p-4">
                                <button
                                    className={secondaryButton}
                                    disabled={current === 1}
                                    onClick={() => go(current - 1)}
                                >
                                    {t('السابق', 'Previous')}
                                </button>
                                {current}
                                <button className={secondaryButton} disabled={!next} onClick={() => go(current + 1)}>
                                    {t('التالي', 'Next')}
                                </button>
                            </nav>
                        )}
                    </section>
                )}
            </section>
        </PublicLayout>
    );
}
