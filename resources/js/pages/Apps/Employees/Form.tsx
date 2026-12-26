import { Form, Head, Link } from '@inertiajs/react';

import PageHeader from '../../../components/erp/PageHeader';
import { cardClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import { CheckIcon } from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import StatusBanner from '../../../components/StatusBanner';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import type { Employee } from '../../../types/erp';

interface Props {
    employee: Employee | null;
}

const copy = {
    ar: {
        metaTitleCreate: 'إضافة موظف',
        metaTitleEdit: 'تعديل موظف',
        eyebrowCreate: 'موظف جديد',
        eyebrowEdit: 'تعديل بيانات الموظف',
        titleCreate: 'إضافة موظف',
        titleEdit: 'تعديل موظف',
        description: 'أدخل بيانات الموظف الأساسية: الاسم والمسمى الوظيفي والقسم والراتب وتاريخ التعيين.',
        backLabel: 'العودة إلى الموظفين',
        sectionTitle: 'بيانات الموظف',
        sectionSubtitle: 'الحقول الاختيارية يمكن تركها فارغة.',
        nameLabel: 'اسم الموظف',
        namePlaceholder: 'مثال: سارة العتيبي',
        jobTitleLabel: 'المسمى الوظيفي',
        jobTitlePlaceholder: 'مثال: محاسبة',
        departmentLabel: 'القسم',
        departmentPlaceholder: 'مثال: المالية',
        emailLabel: 'البريد الإلكتروني',
        emailPlaceholder: 'name@company.com',
        phoneLabel: 'رقم الهاتف',
        phonePlaceholder: '+966 5X XXX XXXX',
        salaryLabel: 'الراتب',
        salaryPlaceholder: '0.000',
        hireDateLabel: 'تاريخ التعيين',
        optional: 'اختياري',
        saveCreate: 'إضافة الموظف',
        saveEdit: 'حفظ التعديلات',
        saving: 'جارٍ الحفظ...',
        cancel: 'إلغاء',
    },
    en: {
        metaTitleCreate: 'Add Employee',
        metaTitleEdit: 'Edit Employee',
        eyebrowCreate: 'New employee',
        eyebrowEdit: 'Edit employee details',
        titleCreate: 'Add Employee',
        titleEdit: 'Edit Employee',
        description: 'Enter the employee’s basic details: name, job title, department, salary and hire date.',
        backLabel: 'Back to employees',
        sectionTitle: 'Employee details',
        sectionSubtitle: 'Optional fields can be left blank.',
        nameLabel: 'Employee name',
        namePlaceholder: 'e.g. Sara Al-Otaibi',
        jobTitleLabel: 'Job title',
        jobTitlePlaceholder: 'e.g. Accountant',
        departmentLabel: 'Department',
        departmentPlaceholder: 'e.g. Finance',
        emailLabel: 'Email address',
        emailPlaceholder: 'name@company.com',
        phoneLabel: 'Phone number',
        phonePlaceholder: '+966 5X XXX XXXX',
        salaryLabel: 'Salary',
        salaryPlaceholder: '0.000',
        hireDateLabel: 'Hire date',
        optional: 'Optional',
        saveCreate: 'Add employee',
        saveEdit: 'Save changes',
        saving: 'Saving...',
        cancel: 'Cancel',
    },
};

export default function EmployeeForm({ employee }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const isEdit = employee !== null;

    return (
        <>
            <Head title={isEdit ? t.metaTitleEdit : t.metaTitleCreate} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />

                    <PageHeader
                        backHref="/employees"
                        backLabel={t.backLabel}
                        eyebrow={isEdit ? t.eyebrowEdit : t.eyebrowCreate}
                        title={isEdit ? t.titleEdit : t.titleCreate}
                        description={t.description}
                    />

                    <div className={`${cardClass} mt-6 p-5 sm:p-7`}>
                        <div className="mb-6">
                            <h2 className="text-base font-semibold text-ink">{t.sectionTitle}</h2>
                            <p className="mt-1 text-xs font-medium text-muted">{t.sectionSubtitle}</p>
                        </div>

                        <Form
                            action={isEdit ? `/employees/${employee.id}` : '/employees'}
                            method={isEdit ? 'put' : 'post'}
                            noValidate
                            className="space-y-6"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <div className="grid gap-5 sm:grid-cols-2">
                                        <FormField
                                            label={t.nameLabel}
                                            name="name"
                                            type="text"
                                            defaultValue={employee?.name ?? ''}
                                            placeholder={t.namePlaceholder}
                                            autoComplete="name"
                                            error={errors.name}
                                            autoFocus
                                        />

                                        <FormField
                                            label={t.jobTitleLabel}
                                            name="job_title"
                                            type="text"
                                            defaultValue={employee?.job_title ?? ''}
                                            placeholder={t.jobTitlePlaceholder}
                                            autoComplete="organization-title"
                                            error={errors.job_title}
                                        />

                                        <FormField
                                            label={t.departmentLabel}
                                            name="department"
                                            type="text"
                                            defaultValue={employee?.department ?? ''}
                                            placeholder={t.departmentPlaceholder}
                                            error={errors.department}
                                        />

                                        <FormField
                                            label={t.emailLabel}
                                            name="email"
                                            type="email"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={employee?.email ?? ''}
                                            placeholder={t.emailPlaceholder}
                                            autoComplete="email"
                                            error={errors.email}
                                            hint={<span className="text-xs text-muted">{t.optional}</span>}
                                        />

                                        <FormField
                                            label={t.phoneLabel}
                                            name="phone"
                                            type="tel"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={employee?.phone ?? ''}
                                            placeholder={t.phonePlaceholder}
                                            autoComplete="tel"
                                            error={errors.phone}
                                            hint={<span className="text-xs text-muted">{t.optional}</span>}
                                        />

                                        <FormField
                                            label={t.salaryLabel}
                                            name="salary"
                                            type="text"
                                            inputMode="decimal"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={employee?.salary ?? ''}
                                            placeholder={t.salaryPlaceholder}
                                            error={errors.salary}
                                        />

                                        <FormField
                                            label={t.hireDateLabel}
                                            name="hire_date"
                                            type="date"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={employee?.hire_date ?? ''}
                                            error={errors.hire_date}
                                        />
                                    </div>

                                    <div className="flex flex-col-reverse gap-3 border-t border-divider pt-6 sm:flex-row sm:items-center sm:justify-end">
                                        <Link href="/employees" className={secondaryButton}>
                                            {t.cancel}
                                        </Link>
                                        <button
                                            type="submit"
                                            disabled={processing}
                                            className={`${primaryButton} disabled:cursor-not-allowed disabled:opacity-60 disabled:hover:translate-y-0`}
                                        >
                                            {processing ? t.saving : isEdit ? t.saveEdit : t.saveCreate}
                                            {!processing && <CheckIcon className="h-4 w-4" />}
                                        </button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </div>
                </section>
            </PublicLayout>
        </>
    );
}
