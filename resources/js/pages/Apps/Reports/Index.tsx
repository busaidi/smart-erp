import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import { Head } from '@inertiajs/react';
import { LinkForModule as Link } from '../../../components/erp/AccessLink';

import PageHeader from '../../../components/erp/PageHeader';
import StatCard, { StatGrid } from '../../../components/erp/StatCard';
import { badgeClass, cardClass, tdClass, thClass, thEndClass } from '../../../components/erp/styles';
import {
    BriefcaseIcon,
    CalculatorIcon,
    ChartIcon,
    CheckIcon,
    ClockIcon,
    PackageIcon,
    ShoppingCartIcon,
    TargetIcon,
    TruckIcon,
} from '../../../components/Icons';
import StatusBanner from '../../../components/StatusBanner';
import {
    accountDisplayName,
    accountKindLabels,
    kindLabel,
    purchaseStatusLabels,
    salesStatusLabels,
    stockStatusLabels,
} from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatAmount, formatOmr, formatNumber } from '../../../lib/format';
import type {
    AccountWithBalance,
    EntityTotal,
    InventoryValuation,
    PayrollByDepartment,
    ReportTotals,
    StatusSummary,
} from '../../../types/erp';

interface Props {
    page: number;
    more: boolean;
    totals: ReportTotals;
    sales_by_status: StatusSummary[];
    purchases_by_status: StatusSummary[];
    inventory_valuation?: InventoryValuation[];
    low_stock?: InventoryValuation[];
    account_balances: AccountWithBalance[];
    payroll_by_department?: PayrollByDepartment[];
    sales_by_customer: EntityTotal[];
    purchases_by_supplier: EntityTotal[];
}

const accountKindTone: Record<string, string> = {
    asset: 'bg-soft text-body',
    liability: 'bg-amber-50 text-amber-700',
    equity: 'bg-soft text-body',
    revenue: 'bg-emerald-50 text-emerald-700',
    expense: 'bg-soft text-body',
};

const salesStatusTone: Record<string, string> = {
    draft: 'bg-soft text-body',
    confirmed: 'bg-soft text-body',
    fulfilled: 'bg-emerald-50 text-emerald-700',
    cancelled: 'bg-red-50 text-red-700',
};

const purchaseStatusTone: Record<string, string> = {
    draft: 'bg-soft text-body',
    ordered: 'bg-soft text-body',
    received: 'bg-emerald-50 text-emerald-700',
    cancelled: 'bg-red-50 text-red-700',
};

const stockStatusTone: Record<string, string> = {
    in: 'bg-emerald-50 text-emerald-700',
    low: 'bg-amber-50 text-amber-700',
    out: 'bg-red-50 text-red-700',
};

const copy = {
    ar: {
        metaTitle: 'التقارير',
        eyebrow: 'التحليل والرقابة',
        title: 'التقارير',
        description: 'نظرة شاملة على المبيعات والمشتريات والمخزون والمحاسبة والرواتب في لوحة واحدة.',
        backLabel: 'لوحة التحكم',
        statSalesRevenue: 'قيمة أوامر البيع المنفذة',
        statSalesRevenueHint: 'أوامر منفذة',
        statPurchases: 'إجمالي المشتريات',
        statPurchasesHint: 'أوامر مستلمة',
        statInventory: 'قيمة المخزون',
        statInventoryHint: 'صنف · كمية',
        itemsUnit: 'صنف',
        unitsUnit: 'وحدة',
        statNetBalance: 'فرق الترحيل',
        statNetBalanceHint: 'المدين ناقص الدائن',
        statOpenSales: 'مبيعات مفتوحة',
        statOpenSalesHint: 'مسودة أو مؤكدة',
        statOpenPurchases: 'مشتريات مفتوحة',
        statOpenPurchasesHint: 'مسودة أو معتمدة',
        statLowStock: 'أصناف تحتاج متابعة',
        statLowStockHint: 'منخفضة أو منتهية',
        hintOutOfStock: 'نفد المخزون',
        statPayroll: 'إجمالي الرواتب',
        statPayrollHint: 'موظف · قسم',
        employeesUnit: 'موظف',
        departmentsUnit: 'قسم',
        salesTitle: 'تقرير المبيعات',
        salesSubtitle: 'توزيع أوامر البيع حسب الحالة وأعلى العملاء قيمة',
        byStatusTitle: 'حسب الحالة',
        byCustomerTitle: 'أعلى العملاء',
        colStatus: 'الحالة',
        colOrders: 'الأوامر',
        colTotal: 'الإجمالي',
        colCustomer: 'العميل',
        colSupplier: 'المورد',
        noSales: 'لا توجد أوامر بيع مسجلة بعد.',
        openLabel: 'المفتوحة',
        purchasesTitle: 'تقرير المشتريات',
        purchasesSubtitle: 'توزيع أوامر الشراء حسب الحالة وأعلى الموردين قيمة',
        bySupplierTitle: 'أعلى الموردين',
        noPurchases: 'لا توجد أوامر شراء مسجلة بعد.',
        inventoryTitle: 'تقرير المخزون',
        inventorySubtitle: 'الأصناف منخفضة أو المنتهية وتقييم المخزون الكامل',
        lowStockTitle: 'تنبيهات المخزون',
        lowStockAllGood: 'جميع الأصناف ضمن حدود المخزون الآمنة.',
        valuationTitle: 'تقييم المخزون',
        colItem: 'الصنف',
        colQuantity: 'الكمية',
        colReorder: 'حد إعادة الطلب',
        colUnitCost: 'تكلفة الوحدة',
        colValue: 'القيمة',
        noInventory: 'لا توجد أصناف في المخزون بعد.',
        noSku: 'بدون رمز',
        accountingTitle: 'التقرير المحاسبي',
        accountingSubtitle: 'أرصدة الحسابات وإجمالي المدين والدائن',
        totalDebit: 'إجمالي المدين',
        totalCredit: 'إجمالي الدائن',
        netBalance: 'فرق الترحيل',
        colCode: 'الرمز',
        colAccount: 'الحساب',
        colKind: 'النوع',
        colBalance: 'الرصيد',
        noAccounts: 'لا توجد حسابات محاسبية بعد.',
        entriesUnit: 'قيود يومية مرحّلة',
        payrollTitle: 'تقرير الرواتب',
        payrollSubtitle: 'إجمالي الرواتب موزعة على الأقسام',
        colDepartment: 'القسم',
        colEmployees: 'الموظفون',
        colTotalSalary: 'إجمالي الرواتب',
        noPayroll: 'لا يوجد موظفون مسجلون بعد.',
        payrollTotal: 'الإجمالي',
    },
    en: {
        metaTitle: 'Reports',
        eyebrow: 'Insights & control',
        title: 'Reports',
        description: 'A comprehensive view of sales, purchases, inventory, accounting and payroll in one place.',
        backLabel: 'Dashboard',
        statSalesRevenue: 'Fulfilled order value',
        statSalesRevenueHint: 'fulfilled orders',
        statPurchases: 'Total purchases',
        statPurchasesHint: 'received orders',
        statInventory: 'Inventory value',
        statInventoryHint: 'items · units',
        itemsUnit: 'items',
        unitsUnit: 'units',
        statNetBalance: 'Posting difference',
        statNetBalanceHint: 'Debit minus credit',
        statOpenSales: 'Open sales',
        statOpenSalesHint: 'Draft or confirmed',
        statOpenPurchases: 'Open purchases',
        statOpenPurchasesHint: 'Draft or ordered',
        statLowStock: 'Items needing attention',
        statLowStockHint: 'Low or out of stock',
        hintOutOfStock: 'out of stock',
        statPayroll: 'Total payroll',
        statPayrollHint: 'employees · departments',
        employeesUnit: 'employees',
        departmentsUnit: 'departments',
        salesTitle: 'Sales report',
        salesSubtitle: 'Sales orders by status and top customers by value',
        byStatusTitle: 'By status',
        byCustomerTitle: 'Top customers',
        colStatus: 'Status',
        colOrders: 'Orders',
        colTotal: 'Total',
        colCustomer: 'Customer',
        colSupplier: 'Supplier',
        noSales: 'No sales orders recorded yet.',
        openLabel: 'Open',
        purchasesTitle: 'Purchases report',
        purchasesSubtitle: 'Purchase orders by status and top suppliers by value',
        bySupplierTitle: 'Top suppliers',
        noPurchases: 'No purchase orders recorded yet.',
        inventoryTitle: 'Inventory report',
        inventorySubtitle: 'Low or out-of-stock items and the full inventory valuation',
        lowStockTitle: 'Stock alerts',
        lowStockAllGood: 'All items are within safe stock levels.',
        valuationTitle: 'Inventory valuation',
        colItem: 'Item',
        colQuantity: 'Quantity',
        colReorder: 'Reorder level',
        colUnitCost: 'Unit cost',
        colValue: 'Value',
        noInventory: 'No inventory items yet.',
        noSku: 'No SKU',
        accountingTitle: 'Accounting report',
        accountingSubtitle: 'Account balances and total debit and credit',
        totalDebit: 'Total debit',
        totalCredit: 'Total credit',
        netBalance: 'Posting difference',
        colCode: 'Code',
        colAccount: 'Account',
        colKind: 'Type',
        colBalance: 'Balance',
        noAccounts: 'No accounting accounts yet.',
        entriesUnit: 'posted journal entries',
        payrollTitle: 'Payroll report',
        payrollSubtitle: 'Total salaries distributed by department',
        colDepartment: 'Department',
        colEmployees: 'Employees',
        colTotalSalary: 'Total salaries',
        noPayroll: 'No employees recorded yet.',
        payrollTotal: 'Total',
    },
};

export default function ReportsIndex({
    totals,
    sales_by_status,
    purchases_by_status,
    inventory_valuation,
    low_stock,
    account_balances,
    payroll_by_department,
    sales_by_customer,
    purchases_by_supplier,
    page,
    more,
}: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const netBalance = Number(totals.net_balance);

    return (
        <>
            <Head title={t.metaTitle} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />
                    <PageHeader
                        backHref="/dashboard"
                        backLabel={t.backLabel}
                        eyebrow={t.eyebrow}
                        title={t.title}
                        description={t.description}
                        action={
                            <>
                                <nav className="flex flex-wrap items-center gap-3 [&>a:not(:first-child)]:underline">
                                    <Link href="/reports/activity" className={secondaryButton}>
                                        {locale === 'ar' ? 'مقارنة الفترات والتصدير' : 'Period comparison and export'}
                                    </Link>
                                    {page > 1 && (
                                        <Link href={`/reports?page=${page - 1}`}>
                                            {locale === 'ar' ? 'السابق' : 'Previous'}
                                        </Link>
                                    )}
                                    {more && (
                                        <Link href={`/reports?page=${page + 1}`}>
                                            {locale === 'ar' ? 'التالي' : 'Next'}
                                        </Link>
                                    )}
                                </nav>
                                <Link className={primaryButton} href="/reports/financial">
                                    {locale === 'ar' ? 'التقارير المالية' : 'Financial reports'}
                                </Link>
                            </>
                        }
                    />

                    <div className="mt-6">
                        <StatGrid>
                            <StatCard
                                label={t.statSalesRevenue}
                                value={<span dir="ltr">{formatAmount(totals.sales_revenue, locale)}</span>}
                                hint={`${formatNumber(totals.fulfilled_sales, locale)} ${t.statSalesRevenueHint}`}
                                icon={<ChartIcon className="h-5 w-5" />}
                                tone="orange"
                            />
                            <StatCard
                                label={t.statPurchases}
                                value={<span dir="ltr">{formatAmount(totals.purchases_total, locale)}</span>}
                                hint={`${formatNumber(totals.received_purchases, locale)} ${t.statPurchasesHint}`}
                                icon={<TruckIcon className="h-5 w-5" />}
                                tone="amber"
                            />
                            {totals.inventory_value !== undefined && (
                                <StatCard
                                    label={t.statInventory}
                                    value={<span dir="ltr">{formatAmount(totals.inventory_value, locale)}</span>}
                                    hint={`${formatNumber(totals.inventory_items, locale)} ${t.itemsUnit} · ${formatNumber(
                                        totals.inventory_quantity,
                                        locale,
                                    )} ${t.unitsUnit}`}
                                    icon={<PackageIcon className="h-5 w-5" />}
                                    tone="violet"
                                />
                            )}
                            <StatCard
                                label={t.statNetBalance}
                                value={<span dir="ltr">{formatOmr(totals.net_balance, locale)}</span>}
                                hint={t.statNetBalanceHint}
                                icon={<CalculatorIcon className="h-5 w-5" />}
                                tone={netBalance < 0 ? 'amber' : 'emerald'}
                            />
                            <StatCard
                                label={t.statOpenSales}
                                value={<span dir="ltr">{formatAmount(totals.open_sales, locale)}</span>}
                                hint={`${t.statOpenSalesHint} · ${formatNumber(totals.open_sales_orders, locale)}`}
                                icon={<ClockIcon className="h-5 w-5" />}
                                tone="sky"
                            />
                            <StatCard
                                label={t.statOpenPurchases}
                                value={<span dir="ltr">{formatAmount(totals.open_purchases, locale)}</span>}
                                hint={`${t.statOpenPurchasesHint} · ${formatNumber(totals.open_purchase_orders, locale)}`}
                                icon={<ShoppingCartIcon className="h-5 w-5" />}
                                tone="sky"
                            />
                            <StatCard
                                label={t.statLowStock}
                                value={
                                    <span dir="ltr">
                                        {formatNumber(totals.low_stock + totals.out_of_stock, locale)}
                                    </span>
                                }
                                hint={`${t.statLowStockHint} · ${formatNumber(totals.out_of_stock, locale)} ${t.hintOutOfStock}`}
                                icon={<TargetIcon className="h-5 w-5" />}
                                tone={totals.low_stock + totals.out_of_stock > 0 ? 'orange' : 'neutral'}
                            />
                            {totals.payroll !== undefined && (
                                <StatCard
                                    label={t.statPayroll}
                                    value={<span dir="ltr">{formatAmount(totals.payroll, locale)}</span>}
                                    hint={`${formatNumber(totals.employees, locale)} ${t.employeesUnit} · ${formatNumber(
                                        totals.departments,
                                        locale,
                                    )} ${t.departmentsUnit}`}
                                    icon={<BriefcaseIcon className="h-5 w-5" />}
                                    tone="emerald"
                                />
                            )}
                        </StatGrid>
                    </div>

                    <div className="mt-6 grid gap-6 lg:grid-cols-2">
                        <section className={`${cardClass} overflow-hidden`}>
                            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-divider px-5 py-4">
                                <div>
                                    <h2 className="text-base font-semibold text-ink">{t.salesTitle}</h2>
                                    <p className="mt-0.5 text-xs font-medium text-muted">{t.salesSubtitle}</p>
                                </div>
                                <span className="rounded-sm bg-soft px-2 py-1 text-xs font-medium text-body">
                                    {t.openLabel}: <span dir="ltr">{formatAmount(totals.open_sales, locale)}</span>
                                </span>
                            </div>

                            <div className="px-6 py-5">
                                <h3 className="text-xs font-semibold tracking-wide text-muted uppercase">
                                    {t.byStatusTitle}
                                </h3>
                                <div className="mt-3 overflow-x-auto">
                                    <table className="w-full min-w-[420px] border-collapse">
                                        <thead>
                                            <tr className="border-b border-divider bg-canvas">
                                                <th className={thClass}>{t.colStatus}</th>
                                                <th className={thClass}>{t.colOrders}</th>
                                                <th className={thEndClass}>{t.colTotal}</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {sales_by_status.map((row) => (
                                                <tr key={row.status} className="border-b border-divider last:border-0">
                                                    <td className={tdClass}>
                                                        <span
                                                            className={`${badgeClass} ${
                                                                salesStatusTone[row.status] ?? 'bg-soft text-body'
                                                            }`}
                                                        >
                                                            {kindLabel(salesStatusLabels, locale, row.status)}
                                                        </span>
                                                    </td>
                                                    <td className={`${tdClass} font-medium`}>
                                                        <span dir="ltr">{formatNumber(row.orders, locale)}</span>
                                                    </td>
                                                    <td className={`${tdClass} text-end font-semibold text-ink`}>
                                                        <span dir="ltr">{formatAmount(row.total, locale)}</span>
                                                    </td>
                                                </tr>
                                            ))}
                                        </tbody>
                                    </table>
                                </div>

                                <h3 className="mt-6 text-xs font-semibold tracking-wide text-muted uppercase">
                                    {t.byCustomerTitle}
                                </h3>
                                {sales_by_customer.length === 0 ? (
                                    <p className="mt-3 rounded-md bg-canvas px-4 py-4 text-sm text-muted">
                                        {t.noSales}
                                    </p>
                                ) : (
                                    <div className="mt-3 overflow-x-auto">
                                        <table className="w-full min-w-[420px] border-collapse">
                                            <thead>
                                                <tr className="border-b border-divider bg-canvas">
                                                    <th className={thClass}>{t.colCustomer}</th>
                                                    <th className={thClass}>{t.colOrders}</th>
                                                    <th className={thEndClass}>{t.colTotal}</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {sales_by_customer.map((row) => (
                                                    <tr
                                                        key={row.entity_id}
                                                        className="border-b border-divider last:border-0"
                                                    >
                                                        <td className={`${tdClass} font-medium text-ink`}>
                                                            {row.entity_name} <bdi dir="ltr">#{row.entity_id}</bdi>
                                                        </td>
                                                        <td className={`${tdClass} font-medium`}>
                                                            <span dir="ltr">{formatNumber(row.orders, locale)}</span>
                                                        </td>
                                                        <td className={`${tdClass} text-end font-semibold text-ink`}>
                                                            <span dir="ltr">{formatAmount(row.total, locale)}</span>
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                )}
                            </div>
                        </section>

                        <section className={`${cardClass} overflow-hidden`}>
                            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-divider px-5 py-4">
                                <div>
                                    <h2 className="text-base font-semibold text-ink">{t.purchasesTitle}</h2>
                                    <p className="mt-0.5 text-xs font-medium text-muted">{t.purchasesSubtitle}</p>
                                </div>
                                <span className="rounded-full bg-amber-50 px-3 py-1 text-xs font-medium text-amber-700">
                                    {t.openLabel}: <span dir="ltr">{formatAmount(totals.open_purchases, locale)}</span>
                                </span>
                            </div>

                            <div className="px-6 py-5">
                                <h3 className="text-xs font-semibold tracking-wide text-muted uppercase">
                                    {t.byStatusTitle}
                                </h3>
                                <div className="mt-3 overflow-x-auto">
                                    <table className="w-full min-w-[420px] border-collapse">
                                        <thead>
                                            <tr className="border-b border-divider bg-canvas">
                                                <th className={thClass}>{t.colStatus}</th>
                                                <th className={thClass}>{t.colOrders}</th>
                                                <th className={thEndClass}>{t.colTotal}</th>
                                            </tr>
                                        </thead>
                                        <tbody>
                                            {purchases_by_status.map((row) => (
                                                <tr key={row.status} className="border-b border-divider last:border-0">
                                                    <td className={tdClass}>
                                                        <span
                                                            className={`${badgeClass} ${
                                                                purchaseStatusTone[row.status] ?? 'bg-soft text-body'
                                                            }`}
                                                        >
                                                            {kindLabel(purchaseStatusLabels, locale, row.status)}
                                                        </span>
                                                    </td>
                                                    <td className={`${tdClass} font-medium`}>
                                                        <span dir="ltr">{formatNumber(row.orders, locale)}</span>
                                                    </td>
                                                    <td className={`${tdClass} text-end font-semibold text-ink`}>
                                                        <span dir="ltr">{formatAmount(row.total, locale)}</span>
                                                    </td>
                                                </tr>
                                            ))}
                                        </tbody>
                                    </table>
                                </div>

                                <h3 className="mt-6 text-xs font-semibold tracking-wide text-muted uppercase">
                                    {t.bySupplierTitle}
                                </h3>
                                {purchases_by_supplier.length === 0 ? (
                                    <p className="mt-3 rounded-md bg-canvas px-4 py-4 text-sm text-muted">
                                        {t.noPurchases}
                                    </p>
                                ) : (
                                    <div className="mt-3 overflow-x-auto">
                                        <table className="w-full min-w-[420px] border-collapse">
                                            <thead>
                                                <tr className="border-b border-divider bg-canvas">
                                                    <th className={thClass}>{t.colSupplier}</th>
                                                    <th className={thClass}>{t.colOrders}</th>
                                                    <th className={thEndClass}>{t.colTotal}</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {purchases_by_supplier.map((row) => (
                                                    <tr
                                                        key={row.entity_id}
                                                        className="border-b border-divider last:border-0"
                                                    >
                                                        <td className={`${tdClass} font-medium text-ink`}>
                                                            {row.entity_name} <bdi dir="ltr">#{row.entity_id}</bdi>
                                                        </td>
                                                        <td className={`${tdClass} font-medium`}>
                                                            <span dir="ltr">{formatNumber(row.orders, locale)}</span>
                                                        </td>
                                                        <td className={`${tdClass} text-end font-semibold text-ink`}>
                                                            <span dir="ltr">{formatAmount(row.total, locale)}</span>
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                )}
                            </div>
                        </section>
                    </div>

                    {inventory_valuation && low_stock && (
                        <section className={`${cardClass} mt-6 overflow-hidden`}>
                            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-divider px-5 py-4">
                                <div>
                                    <h2 className="text-base font-semibold text-ink">{t.inventoryTitle}</h2>
                                    <p className="mt-0.5 text-xs font-medium text-muted">{t.inventorySubtitle}</p>
                                </div>
                                <span className="rounded-sm bg-soft px-2 py-1 text-xs font-medium text-body">
                                    {formatNumber(inventory_valuation.length, locale)} {t.itemsUnit}
                                </span>
                            </div>

                            <div className="px-6 py-5">
                                <h3 className="text-xs font-semibold tracking-wide text-muted uppercase">
                                    {t.lowStockTitle}
                                </h3>
                                {low_stock.length === 0 ? (
                                    <p className="mt-3 inline-flex items-center gap-2 rounded-md bg-emerald-50 px-4 py-3 text-sm font-semibold text-emerald-700">
                                        <CheckIcon className="h-4 w-4" />
                                        {t.lowStockAllGood}
                                    </p>
                                ) : (
                                    <div className="mt-3 overflow-x-auto">
                                        <table className="w-full min-w-[640px] border-collapse">
                                            <thead>
                                                <tr className="border-b border-divider bg-canvas">
                                                    <th className={thClass}>{t.colItem}</th>
                                                    <th className={thClass}>{t.colQuantity}</th>
                                                    <th className={thClass}>{t.colReorder}</th>
                                                    <th className={thClass}>{t.colStatus}</th>
                                                    <th className={thEndClass}>{t.colValue}</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {low_stock.map((item) => (
                                                    <tr key={item.id} className="border-b border-divider last:border-0">
                                                        <td className={tdClass}>
                                                            <Link
                                                                href={`/inventory/${item.id}`}
                                                                className="font-semibold text-ink transition hover:text-ink"
                                                            >
                                                                {item.name}
                                                            </Link>
                                                            <p className="mt-0.5 text-xs font-medium text-muted">
                                                                {item.sku ? <span dir="ltr">{item.sku}</span> : t.noSku}
                                                            </p>
                                                        </td>
                                                        <td className={`${tdClass} font-semibold text-ink`}>
                                                            <span dir="ltr">{formatNumber(item.quantity, locale)}</span>
                                                        </td>
                                                        <td className={tdClass}>
                                                            <span dir="ltr">
                                                                {formatNumber(item.reorder_level, locale)}
                                                            </span>
                                                        </td>
                                                        <td className={tdClass}>
                                                            <span
                                                                className={`${badgeClass} ${
                                                                    stockStatusTone[item.stock_status] ?? ''
                                                                }`}
                                                            >
                                                                {kindLabel(
                                                                    stockStatusLabels,
                                                                    locale,
                                                                    item.stock_status,
                                                                )}
                                                            </span>
                                                        </td>
                                                        <td className={`${tdClass} text-end font-semibold text-ink`}>
                                                            <span dir="ltr">{formatAmount(item.value, locale)}</span>
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                )}

                                <h3 className="mt-6 text-xs font-semibold tracking-wide text-muted uppercase">
                                    {t.valuationTitle}
                                </h3>
                                {inventory_valuation.length === 0 ? (
                                    <p className="mt-3 rounded-md bg-canvas px-4 py-4 text-sm text-muted">
                                        {t.noInventory}
                                    </p>
                                ) : (
                                    <div className="mt-3 overflow-x-auto">
                                        <table className="w-full min-w-[720px] border-collapse">
                                            <thead>
                                                <tr className="border-b border-divider bg-canvas">
                                                    <th className={thClass}>{t.colItem}</th>
                                                    <th className={thClass}>{t.colQuantity}</th>
                                                    <th className={thClass}>{t.colUnitCost}</th>
                                                    <th className={thClass}>{t.colValue}</th>
                                                    <th className={thEndClass}>{t.colStatus}</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {inventory_valuation.map((item) => (
                                                    <tr key={item.id} className="border-b border-divider last:border-0">
                                                        <td className={tdClass}>
                                                            <Link
                                                                href={`/inventory/${item.id}`}
                                                                className="font-semibold text-ink transition hover:text-ink"
                                                            >
                                                                {item.name}
                                                            </Link>
                                                            <p className="mt-0.5 text-xs font-medium text-muted">
                                                                {item.sku ? <span dir="ltr">{item.sku}</span> : t.noSku}
                                                            </p>
                                                        </td>
                                                        <td className={`${tdClass} font-medium`}>
                                                            <span dir="ltr">{formatNumber(item.quantity, locale)}</span>
                                                        </td>
                                                        <td className={tdClass}>
                                                            <span dir="ltr">
                                                                {formatAmount(item.unit_cost, locale)}
                                                            </span>
                                                        </td>
                                                        <td className={`${tdClass} font-semibold text-ink`}>
                                                            <span dir="ltr">{formatAmount(item.value, locale)}</span>
                                                        </td>
                                                        <td className={`${tdClass} text-end`}>
                                                            <span
                                                                className={`${badgeClass} ${
                                                                    stockStatusTone[item.stock_status] ?? ''
                                                                }`}
                                                            >
                                                                {kindLabel(
                                                                    stockStatusLabels,
                                                                    locale,
                                                                    item.stock_status,
                                                                )}
                                                            </span>
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                )}
                            </div>
                        </section>
                    )}

                    <div className={`mt-6 grid gap-6 ${payroll_by_department ? 'lg:grid-cols-2' : ''}`}>
                        <section className={`${cardClass} overflow-hidden`}>
                            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-divider px-5 py-4">
                                <div>
                                    <h2 className="text-base font-semibold text-ink">{t.accountingTitle}</h2>
                                    <p className="mt-0.5 text-xs font-medium text-muted">{t.accountingSubtitle}</p>
                                </div>
                                <span className="rounded-sm bg-soft px-2 py-1 text-xs font-medium text-body">
                                    {formatNumber(totals.entries, locale)} {t.entriesUnit}
                                </span>
                            </div>

                            <div className="px-6 py-5">
                                <div className="grid gap-3 sm:grid-cols-3">
                                    <div className="rounded-md border border-divider bg-canvas px-4 py-3">
                                        <p className="text-xs font-medium text-muted">{t.totalDebit}</p>
                                        <p className="mt-1 text-base font-semibold text-ink">
                                            <span dir="ltr">{formatOmr(totals.total_debit, locale)}</span>
                                        </p>
                                    </div>
                                    <div className="rounded-md border border-divider bg-canvas px-4 py-3">
                                        <p className="text-xs font-medium text-muted">{t.totalCredit}</p>
                                        <p className="mt-1 text-base font-semibold text-ink">
                                            <span dir="ltr">{formatOmr(totals.total_credit, locale)}</span>
                                        </p>
                                    </div>
                                    <div className="rounded-md border border-divider bg-canvas px-4 py-3">
                                        <p className="text-xs font-medium text-muted">{t.netBalance}</p>
                                        <p
                                            className={`mt-1 text-base font-semibold ${
                                                netBalance < 0 ? 'text-red-600' : 'text-emerald-700'
                                            }`}
                                        >
                                            <span dir="ltr">{formatOmr(totals.net_balance, locale)}</span>
                                        </p>
                                    </div>
                                </div>

                                {account_balances.length === 0 ? (
                                    <p className="mt-4 rounded-md bg-canvas px-4 py-4 text-sm text-muted">
                                        {t.noAccounts}
                                    </p>
                                ) : (
                                    <div className="mt-4 overflow-x-auto">
                                        <table className="w-full min-w-[460px] border-collapse">
                                            <thead>
                                                <tr className="border-b border-divider bg-canvas">
                                                    <th className={thClass}>{t.colCode}</th>
                                                    <th className={thClass}>{t.colAccount}</th>
                                                    <th className={thClass}>{t.colKind}</th>
                                                    <th className={thEndClass}>{t.colBalance}</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {account_balances.map((account) => (
                                                    <tr
                                                        key={account.id}
                                                        className="border-b border-divider last:border-0"
                                                    >
                                                        <td className={`${tdClass} font-semibold text-ink`}>
                                                            <span dir="ltr">{account.code}</span>
                                                        </td>
                                                        <td className={`${tdClass} font-medium text-ink`}>
                                                            {accountDisplayName(account, locale)}
                                                        </td>
                                                        <td className={tdClass}>
                                                            <span
                                                                className={`${badgeClass} ${
                                                                    accountKindTone[account.kind] ??
                                                                    'bg-soft text-muted'
                                                                }`}
                                                            >
                                                                {kindLabel(accountKindLabels, locale, account.kind)}
                                                            </span>
                                                        </td>
                                                        <td
                                                            className={`${tdClass} text-end font-semibold ${
                                                                Number(account.balance) < 0
                                                                    ? 'text-red-600'
                                                                    : 'text-emerald-700'
                                                            }`}
                                                        >
                                                            <span dir="ltr">{formatOmr(account.balance, locale)}</span>
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                )}
                            </div>
                        </section>

                        {payroll_by_department && totals.payroll !== undefined && (
                            <section className={`${cardClass} overflow-hidden`}>
                                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-divider px-5 py-4">
                                    <div>
                                        <h2 className="text-base font-semibold text-ink">{t.payrollTitle}</h2>
                                        <p className="mt-0.5 text-xs font-medium text-muted">{t.payrollSubtitle}</p>
                                    </div>
                                    <span className="rounded-sm bg-soft px-2 py-1 text-xs font-medium text-body">
                                        {formatNumber(totals.employees, locale)} {t.employeesUnit}
                                    </span>
                                </div>

                                <div className="px-6 py-5">
                                    {payroll_by_department.length === 0 ? (
                                        <p className="rounded-md bg-canvas px-4 py-4 text-sm text-muted">
                                            {t.noPayroll}
                                        </p>
                                    ) : (
                                        <div className="overflow-x-auto">
                                            <table className="w-full min-w-[420px] border-collapse">
                                                <thead>
                                                    <tr className="border-b border-divider bg-canvas">
                                                        <th className={thClass}>{t.colDepartment}</th>
                                                        <th className={thClass}>{t.colEmployees}</th>
                                                        <th className={thEndClass}>{t.colTotalSalary}</th>
                                                    </tr>
                                                </thead>
                                                <tbody>
                                                    {payroll_by_department.map((row) => (
                                                        <tr
                                                            key={row.department}
                                                            className="border-b border-divider last:border-0"
                                                        >
                                                            <td className={`${tdClass} font-medium text-ink`}>
                                                                {row.department}
                                                            </td>
                                                            <td className={`${tdClass} font-medium`}>
                                                                <span dir="ltr">
                                                                    {formatNumber(row.employees, locale)}
                                                                </span>
                                                            </td>
                                                            <td
                                                                className={`${tdClass} text-end font-semibold text-ink`}
                                                            >
                                                                <span dir="ltr">
                                                                    {formatAmount(row.total_salary, locale)}
                                                                </span>
                                                            </td>
                                                        </tr>
                                                    ))}
                                                </tbody>
                                                <tfoot className="bg-canvas">
                                                    <tr className="border-t border-divider">
                                                        <td className={`${tdClass} font-semibold text-ink`}>
                                                            {t.payrollTotal}
                                                        </td>
                                                        <td className={`${tdClass} font-semibold text-ink`}>
                                                            <span dir="ltr">
                                                                {formatNumber(totals.employees, locale)}
                                                            </span>
                                                        </td>
                                                        <td className={`${tdClass} text-end font-semibold text-ink`}>
                                                            <span dir="ltr">
                                                                {formatAmount(totals.payroll, locale)}
                                                            </span>
                                                        </td>
                                                    </tr>
                                                </tfoot>
                                            </table>
                                        </div>
                                    )}
                                </div>
                            </section>
                        )}
                    </div>
                </section>
            </PublicLayout>
        </>
    );
}
