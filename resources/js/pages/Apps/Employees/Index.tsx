import { Head } from '@inertiajs/react';
import { LinkForModule as Link } from '../../../components/erp/AccessLink';
import { useState } from 'react';

import DeleteButton from '../../../components/erp/DeleteButton';
import EmptyState from '../../../components/erp/EmptyState';
import PageHeader from '../../../components/erp/PageHeader';
import StatCard, { StatGrid } from '../../../components/erp/StatCard';
import { badgeClass, cardClass, editButtonClass, tdClass, thClass, thEndClass } from '../../../components/erp/styles';
import {
    BriefcaseIcon,
    CalculatorIcon,
    MailIcon,
    PencilIcon,
    PhoneIcon,
    PlusIcon,
    SearchIcon,
    UsersIcon,
} from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import StatusBanner from '../../../components/StatusBanner';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import { formatAmount, formatDate, formatNumber } from '../../../lib/format';
import type { Employee } from '../../../types/erp';

interface Props {
    employees: Employee[];
}

const copy = {
    ar: {
        metaTitle: 'الموظفون',
        eyebrow: 'الموارد البشرية',
        title: 'الموظفون',
        description: 'بيانات الموظفين والمسميات الوظيفية والأقسام والرواتب وتواريخ التعيين.',
        backLabel: 'لوحة التحكم',
        addEmployee: 'إضافة موظف',
        totalEmployees: 'إجمالي الموظفين',
        totalDepartments: 'الأقسام',
        totalPayroll: 'إجمالي الرواتب',
        searchLabel: 'ابحث في الموظفين',
        searchPlaceholder: 'ابحث بالاسم أو الوظيفة أو القسم...',
        emptyTitle: 'لا يوجد موظفون بعد',
        emptyDescription: 'أضف أول موظف لتظهر بياناته هنا ضمن دليل الموظفين.',
        noResultsTitle: 'لا توجد نتائج مطابقة',
        noResultsDescription: 'جرّب تعديل كلمة البحث أو مسحها لعرض جميع الموظفين.',
        clearSearch: 'مسح البحث',
        colEmployee: 'الموظف',
        colJob: 'المسمى الوظيفي',
        colDepartment: 'القسم',
        colContact: 'بيانات التواصل',
        colSalary: 'الراتب',
        colHireDate: 'تاريخ التعيين',
        colActions: 'الإجراءات',
        edit: 'تعديل',
        delete: 'حذف',
        deleteConfirm: 'هل أنت متأكد من حذف هذا الموظف؟ لا يمكن التراجع عن هذا الإجراء.',
        noContact: 'لا توجد بيانات تواصل',
        defaultInitial: 'م',
    },
    en: {
        metaTitle: 'Employees',
        eyebrow: 'Human Resources',
        title: 'Employees',
        description: 'Employee records, job titles, departments, salaries and hire dates.',
        backLabel: 'Dashboard',
        addEmployee: 'Add employee',
        totalEmployees: 'Total employees',
        totalDepartments: 'Departments',
        totalPayroll: 'Total payroll',
        searchLabel: 'Search employees',
        searchPlaceholder: 'Search by name, job title or department...',
        emptyTitle: 'No employees yet',
        emptyDescription: 'Add your first employee and their record will appear here in the staff directory.',
        noResultsTitle: 'No matching results',
        noResultsDescription: 'Try a different search term, or clear it to see every employee.',
        clearSearch: 'Clear search',
        colEmployee: 'Employee',
        colJob: 'Job title',
        colDepartment: 'Department',
        colContact: 'Contact details',
        colSalary: 'Salary',
        colHireDate: 'Hire date',
        colActions: 'Actions',
        edit: 'Edit',
        delete: 'Delete',
        deleteConfirm: 'Are you sure you want to delete this employee? This action cannot be undone.',
        noContact: 'No contact details',
        defaultInitial: 'U',
    },
};

export default function EmployeesIndex({ employees }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const [query, setQuery] = useState('');

    const normalizedQuery = query.trim().toLowerCase();
    const filtered = employees.filter((employee) => {
        if (normalizedQuery === '') {
            return true;
        }

        return [
            employee.name,
            employee.job_title,
            employee.department,
            employee.email ?? '',
            employee.phone ?? '',
        ].some((value) => value.toLowerCase().includes(normalizedQuery));
    });

    const totalPayroll = employees.reduce((sum, employee) => sum + Number(employee.salary), 0);
    const departments = new Set(employees.map((employee) => employee.department)).size;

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
                                <Link href="/employees/payroll" className={secondaryButton}>
                                    {locale === 'ar' ? 'العقود والحضور والرواتب' : 'Contracts, attendance and payroll'}
                                </Link>
                                <Link href="/employees/create" className={primaryButton}>
                                    <PlusIcon className="h-4 w-4" />
                                    {t.addEmployee}
                                </Link>
                            </>
                        }
                    />

                    {employees.length === 0 ? (
                        <div className="mt-10">
                            <EmptyState
                                icon={<UsersIcon className="h-6 w-6" />}
                                title={t.emptyTitle}
                                description={t.emptyDescription}
                                action={
                                    <Link href="/employees/create" className={primaryButton}>
                                        <PlusIcon className="h-4 w-4" />
                                        {t.addEmployee}
                                    </Link>
                                }
                            />
                        </div>
                    ) : (
                        <>
                            <div className="mt-6">
                                <StatGrid>
                                    <StatCard
                                        label={t.totalEmployees}
                                        value={formatNumber(employees.length, locale)}
                                        icon={<UsersIcon className="h-5 w-5" />}
                                        tone="emerald"
                                    />
                                    <StatCard
                                        label={t.totalDepartments}
                                        value={formatNumber(departments, locale)}
                                        icon={<BriefcaseIcon className="h-5 w-5" />}
                                        tone="sky"
                                    />
                                    <StatCard
                                        label={t.totalPayroll}
                                        value={<span dir="ltr">{formatAmount(totalPayroll, locale)}</span>}
                                        icon={<CalculatorIcon className="h-5 w-5" />}
                                        tone="orange"
                                    />
                                </StatGrid>
                            </div>

                            <div className="mt-8 flex justify-end">
                                <div className="relative w-full sm:w-80">
                                    <label htmlFor="employee-search" className="sr-only">
                                        {t.searchLabel}
                                    </label>
                                    <SearchIcon className="pointer-events-none absolute start-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted" />
                                    <input
                                        id="employee-search"
                                        type="search"
                                        value={query}
                                        onChange={(event) => setQuery(event.target.value)}
                                        placeholder={t.searchPlaceholder}
                                        className="w-full rounded-sm border border-line bg-surface py-2.5 ps-11 pe-4 text-sm text-ink outline-none transition placeholder:text-muted focus:border-ink focus:ring-2 focus:ring-ink/10"
                                    />
                                </div>
                            </div>

                            {filtered.length === 0 ? (
                                <div className={`${cardClass} mt-5 flex flex-col items-center px-6 py-12 text-center`}>
                                    <span className="flex h-14 w-14 items-center justify-center rounded-lg bg-soft text-muted">
                                        <SearchIcon className="h-6 w-6" />
                                    </span>
                                    <h2 className="mt-4 text-base font-semibold text-ink">{t.noResultsTitle}</h2>
                                    <p className="mt-1.5 max-w-sm text-sm leading-7 text-muted">
                                        {t.noResultsDescription}
                                    </p>
                                    <button
                                        type="button"
                                        onClick={() => setQuery('')}
                                        className="mt-5 inline-flex items-center gap-2 rounded-sm border border-line bg-surface px-4 py-2.5 text-sm font-medium text-ink transition hover:border-ink hover:bg-soft"
                                    >
                                        {t.clearSearch}
                                    </button>
                                </div>
                            ) : (
                                <div className={`${cardClass} mt-5 overflow-hidden`}>
                                    <div className="overflow-x-auto">
                                        <table className="w-full min-w-[960px] border-collapse">
                                            <thead className="bg-canvas">
                                                <tr className="border-b border-divider">
                                                    <th className={thClass}>{t.colEmployee}</th>
                                                    <th className={thClass}>{t.colJob}</th>
                                                    <th className={thClass}>{t.colDepartment}</th>
                                                    <th className={thClass}>{t.colContact}</th>
                                                    <th className={thClass}>{t.colSalary}</th>
                                                    <th className={thClass}>{t.colHireDate}</th>
                                                    <th className={thEndClass}>{t.colActions}</th>
                                                </tr>
                                            </thead>
                                            <tbody>
                                                {filtered.map((employee) => (
                                                    <tr
                                                        key={employee.id}
                                                        className="border-b border-divider transition last:border-0 hover:bg-canvas/70"
                                                    >
                                                        <td className={tdClass}>
                                                            <div className="flex items-center gap-3">
                                                                <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-emerald-50 text-sm font-semibold text-emerald-700">
                                                                    {employee.name.trim().charAt(0) || t.defaultInitial}
                                                                </span>
                                                                <p className="font-semibold text-ink">
                                                                    {employee.name}
                                                                </p>
                                                            </div>
                                                        </td>
                                                        <td className={`${tdClass} font-semibold`}>
                                                            {employee.job_title}
                                                        </td>
                                                        <td className={tdClass}>
                                                            <span className={`${badgeClass} bg-soft text-body`}>
                                                                {employee.department}
                                                            </span>
                                                        </td>
                                                        <td className={tdClass}>
                                                            {employee.email || employee.phone ? (
                                                                <div className="space-y-1.5">
                                                                    {employee.email && (
                                                                        <p className="flex items-center gap-2 text-xs font-semibold text-ink">
                                                                            <MailIcon className="h-3.5 w-3.5 shrink-0 text-muted" />
                                                                            <span dir="ltr">{employee.email}</span>
                                                                        </p>
                                                                    )}
                                                                    {employee.phone && (
                                                                        <p className="flex items-center gap-2 text-xs font-semibold text-ink">
                                                                            <PhoneIcon className="h-3.5 w-3.5 shrink-0 text-muted" />
                                                                            <span dir="ltr">{employee.phone}</span>
                                                                        </p>
                                                                    )}
                                                                </div>
                                                            ) : (
                                                                <span className="text-xs text-muted">
                                                                    {t.noContact}
                                                                </span>
                                                            )}
                                                        </td>
                                                        <td className={`${tdClass} font-semibold text-ink`}>
                                                            <span dir="ltr">
                                                                {formatAmount(employee.salary, locale)}
                                                            </span>
                                                        </td>
                                                        <td
                                                            className={`${tdClass} text-xs font-semibold whitespace-nowrap text-muted`}
                                                        >
                                                            {formatDate(employee.hire_date, locale)}
                                                        </td>
                                                        <td className={tdClass}>
                                                            <div className="flex items-center justify-end gap-2">
                                                                <Link
                                                                    href={`/employees/${employee.id}/edit`}
                                                                    aria-label={t.edit}
                                                                    title={t.edit}
                                                                    className={editButtonClass}
                                                                >
                                                                    <PencilIcon className="h-4 w-4" />
                                                                </Link>
                                                                <DeleteButton
                                                                    action={`/employees/${employee.id}`}
                                                                    label={t.delete}
                                                                    confirmMessage={t.deleteConfirm}
                                                                />
                                                            </div>
                                                        </td>
                                                    </tr>
                                                ))}
                                            </tbody>
                                        </table>
                                    </div>
                                </div>
                            )}
                        </>
                    )}
                </section>
            </PublicLayout>
        </>
    );
}
