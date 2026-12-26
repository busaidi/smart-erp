import { primaryButton } from '../components/public/buttons';
import { Head, Link, usePage } from '@inertiajs/react';
import { useState, type ComponentType, type SVGProps } from 'react';

import ForwardArrow from '../components/ForwardArrow';
import { RustArtwork } from '../components/RustArtwork';
import {
    BriefcaseIcon,
    BuildingIcon,
    UsersIcon,
    GlobeIcon,
    CalculatorIcon,
    FileChartIcon,
    LayoutGridIcon,
    PackageIcon,
    SearchIcon,
    ShoppingCartIcon,
    SparklesIcon,
    TruckIcon,
} from '../components/Icons';
import StatCard, { StatGrid, type StatTone } from '../components/erp/StatCard';
import { cardClass } from '../components/erp/styles';
import StatusBanner from '../components/StatusBanner';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';
import { formatNumber } from '../lib/format';
import type { User, SharedProps } from '../types';
import type { DashboardStats } from '../types/erp';

interface Props {
    user: User;
    stats: Partial<DashboardStats>;
}

type AppKey =
    | 'entities'
    | 'sales'
    | 'purchases'
    | 'inventory'
    | 'accounting'
    | 'reports'
    | 'employees'
    | 'pos'
    | 'crm'
    | 'assets'
    | 'projects'
    | 'manufacturing'
    | 'currencies';

type CategoryKey = 'relations' | 'inventory' | 'accounting' | 'people' | 'operations';

type StatKey = keyof DashboardStats;

interface BaseApp {
    key: AppKey;
    icon: ComponentType<SVGProps<SVGSVGElement>>;
    tone: StatTone;
    category: CategoryKey;
}

type AppDef = BaseApp & ({ status: 'live'; href: string; statKey: StatKey } | { status: 'soon' });

const categoryOrder: CategoryKey[] = ['relations', 'inventory', 'accounting', 'people', 'operations'];

const appDefs: AppDef[] = [
    {
        key: 'entities',
        category: 'relations',
        icon: BuildingIcon,
        tone: 'orange',
        status: 'live',
        href: '/entities',
        statKey: 'entities',
    },
    {
        key: 'sales',
        category: 'relations',
        icon: ShoppingCartIcon,
        tone: 'emerald',
        status: 'live',
        href: '/sales',
        statKey: 'sales_orders',
    },
    {
        key: 'purchases',
        category: 'relations',
        icon: TruckIcon,
        tone: 'amber',
        status: 'live',
        href: '/purchases',
        statKey: 'purchase_orders',
    },
    {
        key: 'inventory',
        category: 'inventory',
        icon: PackageIcon,
        tone: 'violet',
        status: 'live',
        href: '/inventory',
        statKey: 'inventory_items',
    },
    {
        key: 'accounting',
        category: 'accounting',
        icon: CalculatorIcon,
        tone: 'sky',
        status: 'live',
        href: '/accounting',
        statKey: 'accounts',
    },
    {
        key: 'reports',
        category: 'accounting',
        icon: FileChartIcon,
        tone: 'neutral',
        status: 'live',
        href: '/reports',
        statKey: 'entries',
    },
    {
        key: 'employees',
        category: 'people',
        icon: BriefcaseIcon,
        tone: 'emerald',
        status: 'live',
        href: '/employees',
        statKey: 'employees',
    },
    {
        key: 'pos',
        category: 'relations',
        icon: ShoppingCartIcon,
        tone: 'sky',
        status: 'live',
        href: '/pos',
        statKey: 'pos_shifts',
    },
    {
        key: 'crm',
        category: 'relations',
        icon: UsersIcon,
        tone: 'sky',
        status: 'live',
        href: '/crm',
        statKey: 'opportunities',
    },
    {
        key: 'assets',
        category: 'accounting',
        icon: BuildingIcon,
        tone: 'sky',
        status: 'live',
        href: '/assets',
        statKey: 'fixed_assets',
    },
    {
        key: 'projects',
        category: 'operations',
        icon: BriefcaseIcon,
        tone: 'sky',
        status: 'live',
        href: '/projects',
        statKey: 'projects',
    },
    {
        key: 'manufacturing',
        category: 'operations',
        icon: PackageIcon,
        tone: 'sky',
        status: 'live',
        href: '/manufacturing',
        statKey: 'production_orders',
    },
    {
        key: 'currencies',
        category: 'accounting',
        icon: GlobeIcon,
        tone: 'sky',
        status: 'live',
        href: '/currencies',
        statKey: 'exchange_rates',
    },
];

const statCards: { key: StatKey; icon: ComponentType<SVGProps<SVGSVGElement>>; tone: StatTone }[] = [
    { key: 'entities', icon: BuildingIcon, tone: 'orange' },
    { key: 'inventory_items', icon: PackageIcon, tone: 'violet' },
    { key: 'accounts', icon: CalculatorIcon, tone: 'sky' },
    { key: 'employees', icon: BriefcaseIcon, tone: 'emerald' },
];

const toneClasses: Record<StatTone, string> = {
    orange: 'bg-ink/10 text-ink',
    emerald: 'bg-soft text-body',
    amber: 'bg-soft text-body',
    sky: 'bg-soft text-body',
    violet: 'bg-soft text-body',
    neutral: 'bg-soft text-body',
};

const copy = {
    ar: {
        metaTitle: 'لوحة التحكم',
        badge: 'مركز التطبيقات',
        greeting: 'مرحباً بعودتك،',
        intro: 'اختر التطبيق الذي تريد العمل عليه. كل أدوات مؤسستك — الجهات والمحاسبة والمخزون والموارد البشرية — في مكان واحد.',
        statsTitle: 'نظرة سريعة على بياناتك',
        appsTitle: 'التطبيقات',
        appsSubtitle: 'افتح أي تطبيق للبدء، أو استخدم البحث للوصول السريع.',
        searchLabel: 'ابحث في التطبيقات',
        searchPlaceholder: 'ابحث عن تطبيق... مثل المحاسبة أو المخزون',
        noResultsTitle: 'لا توجد تطبيقات مطابقة',
        noResultsText: 'جرّب كلمة بحث أخرى أو امسح البحث لعرض جميع التطبيقات.',
        clearSearch: 'مسح البحث',
        live: 'جاهز للاستخدام',
        soon: 'قريباً',
        openApp: 'فتح التطبيق',
        soonHint: 'نعمل على تجهيز هذا التطبيق',
        stats: {
            pos_shifts: 'ورديات',
            opportunities: 'فرص',
            fixed_assets: 'أصول',
            projects: 'مشاريع',
            production_orders: 'أوامر إنتاج',
            exchange_rates: 'أسعار صرف',
            entities: 'جهة مسجلة',
            inventory_items: 'صنف في المخزون',
            accounts: 'حساب محاسبي',
            employees: 'موظف',
            sales_orders: 'أمر بيع',
            purchase_orders: 'أمر شراء',
            entries: 'قيود يومية مرحّلة',
        },
        categories: {
            operations: { title: 'العمليات', subtitle: 'المشاريع وتخطيط الإنتاج' },
            relations: { title: 'العملاء والجهات', subtitle: 'العملاء والموردون ودورة البيع والشراء' },
            inventory: { title: 'المخزون', subtitle: 'الأصناف والكميات وحركات الإدخال والإخراج' },
            accounting: { title: 'المحاسبة والمالية', subtitle: 'شجرة الحسابات وقيود اليومية والتقارير' },
            people: { title: 'الموارد البشرية', subtitle: 'الموظفون والأقسام والرواتب' },
        },
        apps: {
            pos: { name: 'نقاط البيع', description: 'ورديات الصندوق والمقبوضات النقدية وفروق الإقفال.' },
            crm: { name: 'إدارة الفرص', description: 'متابعة العملاء المحتملين ومراحل البيع وقيمة الفرص.' },
            assets: { name: 'الأصول الثابتة', description: 'سجل الأصول وحالة الصيانة وتقدير الإهلاك.' },
            projects: { name: 'المشاريع', description: 'ميزانيات المشاريع ومراكز التكلفة وإنجاز المهام.' },
            manufacturing: { name: 'التصنيع', description: 'تخطيط الإنتاج واحتياجات المواد وتسجيل الهدر.' },
            currencies: { name: 'العملات', description: 'سجل أسعار الصرف والتحويل إلى الريال العُماني.' },
            entities: {
                name: 'الجهات والعملاء',
                description: 'سجل موحد للعملاء والموردين مع بيانات التواصل والعناوين والملاحظات.',
            },
            sales: {
                name: 'المبيعات',
                description: 'عروض الأسعار وفواتير البيع وإدارة دورة البيع للعملاء.',
            },
            purchases: {
                name: 'المشتريات',
                description: 'أوامر الشراء وفواتير الموردين ومتابعة الاستلام.',
            },
            inventory: {
                name: 'المخزون',
                description: 'إدارة الأصناف والكميات وتكلفة الوحدة وحدود إعادة الطلب وحركات الإدخال والإخراج.',
            },
            accounting: {
                name: 'المحاسبة',
                description: 'شجرة الحسابات، قيود يومية، وأرصدة الحسابات بعد الترحيل.',
            },
            reports: {
                name: 'التقارير',
                description: 'تقارير مالية وتشغيلية شاملة تساعدك على اتخاذ القرار.',
            },
            employees: {
                name: 'الموظفون',
                description: 'بيانات الموظفين والمسميات الوظيفية والأقسام والرواتب وتواريخ التعيين.',
            },
        },
    },
    en: {
        metaTitle: 'Dashboard',
        badge: 'App Center',
        greeting: 'Welcome back,',
        intro: 'Pick the app you want to work in. All of your organization’s tools — entities, accounting, inventory and HR — live in one place.',
        statsTitle: 'Your data at a glance',
        appsTitle: 'Apps',
        appsSubtitle: 'Open any app to get started, or use search to find one quickly.',
        searchLabel: 'Search apps',
        searchPlaceholder: 'Search apps... e.g. accounting or inventory',
        noResultsTitle: 'No matching apps',
        noResultsText: 'Try a different search term, or clear the search to see every app.',
        clearSearch: 'Clear search',
        live: 'Ready',
        soon: 'Coming soon',
        openApp: 'Open app',
        soonHint: 'We are still building this app',
        stats: {
            pos_shifts: 'shifts',
            opportunities: 'opportunities',
            fixed_assets: 'assets',
            projects: 'projects',
            production_orders: 'orders',
            exchange_rates: 'rates',
            entities: 'registered entities',
            inventory_items: 'items in stock',
            accounts: 'accounts',
            employees: 'employees',
            sales_orders: 'sales orders',
            purchase_orders: 'purchase orders',
            entries: 'journal entries',
        },
        categories: {
            operations: { title: 'Operations', subtitle: 'Projects and production planning' },
            relations: {
                title: 'Customers & Entities',
                subtitle: 'Customers, suppliers and the sales & purchasing cycle',
            },
            inventory: { title: 'Inventory', subtitle: 'Items, quantities and stock movements' },
            accounting: { title: 'Accounting & Finance', subtitle: 'Chart of accounts, journal entries and reports' },
            people: { title: 'Human Resources', subtitle: 'Employees, departments and salaries' },
        },
        apps: {
            pos: { name: 'Point of sale', description: 'Cash shifts, receipts and closing differences.' },
            crm: { name: 'CRM', description: 'Track leads, sales stages and opportunity values.' },
            assets: { name: 'Fixed assets', description: 'Asset register, maintenance and estimated depreciation.' },
            projects: { name: 'Projects', description: 'Project budgets, cost centres and task progress.' },
            manufacturing: { name: 'Manufacturing', description: 'Plan output, material requirements and waste.' },
            currencies: { name: 'Currencies', description: 'Exchange rate history and conversion to OMR.' },
            entities: {
                name: 'Entities & Contacts',
                description: 'A single register of customers and suppliers with contact details, addresses and notes.',
            },
            sales: {
                name: 'Sales',
                description: 'Quotes, sales invoices and the full sales cycle for your customers.',
            },
            purchases: {
                name: 'Purchases',
                description: 'Purchase orders, supplier invoices and receiving follow-up.',
            },
            inventory: {
                name: 'Inventory',
                description: 'Manage items, quantities, unit cost, reorder levels and stock in/out movements.',
            },
            accounting: {
                name: 'Accounting',
                description: 'Chart of accounts, debit and credit entries, and live balances for every account.',
            },
            reports: {
                name: 'Reports',
                description: 'Comprehensive financial and operational reports to support decision making.',
            },
            employees: {
                name: 'Employees',
                description: 'Employee records, job titles, departments, salaries and hire dates.',
            },
        },
    },
};

export default function Dashboard({ user, stats }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const [query, setQuery] = useState('');
    const periods = usePage<SharedProps>().props.permissions.includes('accounting.periods');

    const normalizedQuery = query.trim().toLowerCase();
    const assigned = Object.keys(stats).length > 0;
    const filteredApps = appDefs.filter((app) => {
        if (app.status === 'live' && !(app.statKey in stats)) return false;
        if (normalizedQuery === '') {
            return true;
        }

        const fields = [
            copy.ar.apps[app.key].name,
            copy.ar.apps[app.key].description,
            copy.en.apps[app.key].name,
            copy.en.apps[app.key].description,
        ];

        return fields.some((text) => text.toLowerCase().includes(normalizedQuery));
    });

    return (
        <>
            <Head title={t.metaTitle} />

            <PublicLayout workspace>
                <section className="relative overflow-hidden">
                    <div className="relative page-container py-7 sm:py-10">
                        <StatusBanner />

                        <div className="group flex flex-col-reverse overflow-hidden rounded-lg border border-line bg-surface shadow-panel md:flex-row">
                            <div className="min-w-0 flex-1 p-6 sm:p-9">
                                <span className="inline-flex items-center gap-2 text-xs font-medium text-muted">
                                    <LayoutGridIcon className="h-3.5 w-3.5" />
                                    {t.badge}
                                </span>
                                <h1 className="mt-4 text-2xl leading-[1.5] font-semibold break-words text-ink">
                                    {t.greeting} {user.name}
                                </h1>
                                <p className="mt-2 max-w-lg text-sm leading-6 text-muted">{t.intro}</p>

                                <div className="mt-5 flex flex-wrap items-center gap-x-4 gap-y-1">
                                    {!user.disabled && (
                                        <>
                                            <Link href="/work" className={primaryButton}>
                                                {locale === 'ar' ? 'الموافقات والتنبيهات' : 'Approvals and alerts'}
                                            </Link>
                                            <Link
                                                href="/profile"
                                                className="px-1 py-2 text-sm underline underline-offset-4"
                                            >
                                                {locale === 'ar' ? 'ملفي الشخصي' : 'My profile'}
                                            </Link>
                                        </>
                                    )}
                                    {periods && (
                                        <Link
                                            href="/admin/settings"
                                            className="px-1 py-2 text-sm underline underline-offset-4"
                                        >
                                            {user.role === 'admin'
                                                ? locale === 'ar'
                                                    ? 'إعدادات الشركة'
                                                    : 'Company settings'
                                                : locale === 'ar'
                                                  ? 'الفترات المالية'
                                                  : 'Fiscal periods'}
                                        </Link>
                                    )}
                                    {user.role === 'admin' && !user.disabled && (
                                        <Link href="/admin" className="px-1 py-2 text-sm underline underline-offset-4">
                                            {locale === 'ar' ? 'إدارة المستخدمين والصلاحيات' : 'Users & permissions'}
                                        </Link>
                                    )}
                                </div>
                            </div>
                            <div className="relative h-32 overflow-hidden md:h-auto md:w-[39%]" aria-hidden="true">
                                <RustArtwork />
                            </div>
                        </div>

                        {assigned && (
                            <div className="mt-8">
                                <h2 className="text-base font-semibold text-ink">{t.statsTitle}</h2>
                                <div className="mt-4">
                                    <StatGrid>
                                        {statCards
                                            .filter((card) => card.key in stats)
                                            .map((card) => {
                                                const Icon = card.icon;
                                                const app = appDefs.find(
                                                    (a) => a.status === 'live' && a.statKey === card.key,
                                                );

                                                return (
                                                    <Link
                                                        key={card.key}
                                                        href={app?.status === 'live' ? app.href : '/dashboard'}
                                                    >
                                                        <StatCard
                                                            label={t.stats[card.key]}
                                                            value={formatNumber(stats[card.key] ?? 0, locale)}
                                                            icon={<Icon className="h-5 w-5" />}
                                                            tone={card.tone}
                                                        />
                                                    </Link>
                                                );
                                            })}
                                    </StatGrid>
                                </div>
                            </div>
                        )}

                        <div className="mt-9 flex flex-col gap-4 md:flex-row md:items-end md:justify-between">
                            <div>
                                <h2 className="text-xl font-semibold tracking-tight text-ink">{t.appsTitle}</h2>
                                <p className="mt-1.5 text-sm text-muted">
                                    {assigned
                                        ? t.appsSubtitle
                                        : locale === 'ar'
                                          ? 'حسابك بانتظار تعيين القسم من المسؤول.'
                                          : 'Your account is awaiting department assignment.'}
                                </p>
                            </div>

                            {assigned && (
                                <div className="relative w-full md:w-80">
                                    <label htmlFor="app-search" className="sr-only">
                                        {t.searchLabel}
                                    </label>
                                    <SearchIcon className="pointer-events-none absolute start-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
                                    <input
                                        id="app-search"
                                        type="search"
                                        value={query}
                                        onChange={(event) => setQuery(event.target.value)}
                                        placeholder={t.searchPlaceholder}
                                        className="w-full rounded-sm border border-line bg-surface py-2.5 ps-11 pe-4 text-sm text-ink outline-none transition placeholder:text-muted focus:border-ink focus:ring-2 focus:ring-ink/10"
                                    />
                                </div>
                            )}
                        </div>

                        {!assigned ? null : filteredApps.length === 0 ? (
                            <div className={`${cardClass} mt-8 flex flex-col items-center px-6 py-12 text-center`}>
                                <span className="flex h-14 w-14 items-center justify-center rounded-lg bg-soft text-muted">
                                    <SearchIcon className="h-6 w-6" />
                                </span>
                                <h3 className="mt-4 text-base font-semibold text-ink">{t.noResultsTitle}</h3>
                                <p className="mt-1.5 max-w-sm text-sm leading-7 text-muted">{t.noResultsText}</p>
                                <button
                                    type="button"
                                    onClick={() => setQuery('')}
                                    className="mt-5 inline-flex items-center gap-2 rounded-sm border border-line bg-surface px-4 py-2.5 text-sm font-medium text-ink transition hover:border-ink hover:bg-soft"
                                >
                                    {t.clearSearch}
                                </button>
                            </div>
                        ) : (
                            categoryOrder.map((category) => {
                                const apps = filteredApps.filter((app) => app.category === category);

                                if (apps.length === 0) {
                                    return null;
                                }

                                return (
                                    <section key={category} className="mt-9">
                                        <div className="mb-4 flex flex-wrap items-baseline gap-x-3 gap-y-1">
                                            <h3 className="text-base font-semibold text-ink">
                                                {t.categories[category].title}
                                            </h3>
                                            <span className="text-xs font-medium text-muted">
                                                {t.categories[category].subtitle}
                                            </span>
                                        </div>

                                        <div className="grid gap-px overflow-hidden rounded-lg border border-line bg-divider sm:grid-cols-[repeat(auto-fit,minmax(17rem,1fr))]">
                                            {apps.map((app) => {
                                                const Icon = app.icon;
                                                const appCopy = t.apps[app.key];

                                                if (app.status === 'live') {
                                                    return (
                                                        <Link
                                                            key={app.key}
                                                            href={app.href}
                                                            className="group relative flex min-w-0 flex-col bg-surface p-5 transition-colors hover:bg-soft focus-visible:-outline-offset-2"
                                                        >
                                                            <div className="flex items-start justify-between gap-3">
                                                                <span
                                                                    className={`flex size-8 items-center justify-center rounded-sm ${toneClasses[app.tone]}`}
                                                                >
                                                                    <Icon className="h-6 w-6" />
                                                                </span>
                                                                <span className="inline-flex items-center gap-1.5 py-1 text-[11px] font-medium text-body">
                                                                    <span className="h-1.5 w-1.5 rounded-full bg-ink" />
                                                                    {t.live}
                                                                </span>
                                                            </div>

                                                            <h4 className="mt-3 text-base font-semibold text-ink transition group-hover:text-ink">
                                                                {appCopy.name}
                                                            </h4>
                                                            <p className="mt-1.5 flex-1 text-sm leading-6 text-muted">
                                                                {appCopy.description}
                                                            </p>

                                                            <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-divider pt-3">
                                                                <span className="text-xs font-medium text-muted">
                                                                    {formatNumber(stats[app.statKey] ?? 0, locale)}{' '}
                                                                    {t.stats[app.statKey]}
                                                                </span>
                                                                <span className="inline-flex items-center gap-1.5 text-sm font-semibold text-ink">
                                                                    {t.openApp}
                                                                    <ForwardArrow className="h-4 w-4 transition group-hover:translate-x-0.5 rtl:group-hover:-translate-x-0.5" />
                                                                </span>
                                                            </div>
                                                        </Link>
                                                    );
                                                }

                                                return (
                                                    <div
                                                        key={app.key}
                                                        aria-disabled="true"
                                                        className="flex min-w-0 flex-col bg-canvas p-5"
                                                    >
                                                        <div className="flex items-start justify-between gap-3">
                                                            <span
                                                                className={`flex size-8 items-center justify-center rounded-sm ${toneClasses[app.tone]}`}
                                                            >
                                                                <Icon className="h-6 w-6" />
                                                            </span>
                                                            <span className="inline-flex items-center gap-1.5 py-1 text-[11px] font-medium text-muted">
                                                                <SparklesIcon className="h-3 w-3" />
                                                                {t.soon}
                                                            </span>
                                                        </div>

                                                        <h4 className="mt-3 text-base font-semibold text-body">
                                                            {appCopy.name}
                                                        </h4>
                                                        <p className="mt-1.5 flex-1 text-sm leading-6 text-muted">
                                                            {appCopy.description}
                                                        </p>

                                                        <div className="mt-6 border-t border-divider pt-4 text-xs font-medium text-muted">
                                                            {t.soonHint}
                                                        </div>
                                                    </div>
                                                );
                                            })}
                                        </div>
                                    </section>
                                );
                            })
                        )}
                    </div>
                </section>
            </PublicLayout>
        </>
    );
}
