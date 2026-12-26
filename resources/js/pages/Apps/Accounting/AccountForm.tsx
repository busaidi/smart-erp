import { Form, Head, Link } from '@inertiajs/react';

import PageHeader from '../../../components/erp/PageHeader';
import { cardClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import { CheckIcon } from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import SelectField from '../../../components/SelectField';
import StatusBanner from '../../../components/StatusBanner';
import { accountDisplayName, accountKindLabels } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import type { Account } from '../../../types/erp';

interface Props {
    account: Account | null;
    accounts: Account[];
}

const kinds = ['asset', 'liability', 'equity', 'revenue', 'expense'] as const;

const copy = {
    ar: {
        metaTitleCreate: 'إضافة حساب',
        metaTitleEdit: 'تعديل حساب',
        eyebrowCreate: 'حساب محاسبي جديد',
        eyebrowEdit: 'تعديل بيانات الحساب',
        titleCreate: 'إضافة حساب',
        titleEdit: 'تعديل حساب',
        description: 'أدخل رمز الحساب واسمه ونوعه، ويمكنك ربطه بحساب أب ضمن شجرة الحسابات.',
        backLabel: 'العودة إلى المحاسبة',
        sectionTitle: 'بيانات الحساب',
        sectionSubtitle: 'رمز الحساب واسمه ونوعه حقول مطلوبة.',
        codeLabel: 'رمز الحساب',
        codePlaceholder: 'مثال: 100002',
        nameLabel: 'اسم الحساب',
        namePlaceholder: 'مثال: الصندوق',
        nameEnLabel: 'الاسم بالإنجليزية (اختياري)',
        nameEnPlaceholder: 'مثال: Cash on Hand',
        kindLabel: 'نوع الحساب',
        kindHint: 'يحدد طبيعة الحساب في التقارير المالية',
        parentLabel: 'الحساب الأب (اختياري)',
        parentNone: 'بدون حساب أب (مستوى رئيسي)',
        parentHint: 'اختر حساب مجموعة لتصنيف هذا الحساب ضمن الشجرة.',
        groupLabel: 'حساب مجموعة (للتجميع فقط)',
        groupHint: 'حسابات المجموعة لا تُسجّل عليها قيود؛ استخدمها لبناء مستويات شجرة الحسابات.',
        saveCreate: 'إنشاء الحساب',
        saveEdit: 'حفظ التعديلات',
        saving: 'جارٍ الحفظ...',
        cancel: 'إلغاء',
    },
    en: {
        metaTitleCreate: 'Add Account',
        metaTitleEdit: 'Edit Account',
        eyebrowCreate: 'New account',
        eyebrowEdit: 'Edit account details',
        titleCreate: 'Add Account',
        titleEdit: 'Edit Account',
        description:
            'Enter the account code, name and type. You can optionally place it under a parent group in the chart of accounts.',
        backLabel: 'Back to accounting',
        sectionTitle: 'Account details',
        sectionSubtitle: 'Account code, name and type are required.',
        codeLabel: 'Account code',
        codePlaceholder: 'e.g. 100002',
        nameLabel: 'Account name',
        namePlaceholder: 'e.g. Cash on Hand',
        nameEnLabel: 'English name (optional)',
        nameEnPlaceholder: 'e.g. Cash on Hand',
        kindLabel: 'Account type',
        kindHint: 'Determines how the account is classified in financial reports',
        parentLabel: 'Parent account (optional)',
        parentNone: 'No parent (top level)',
        parentHint: 'Choose a group account to place this account in the tree.',
        groupLabel: 'Group account (heading only)',
        groupHint: 'Group accounts cannot receive journal entries; use them to build chart hierarchy levels.',
        saveCreate: 'Create account',
        saveEdit: 'Save changes',
        saving: 'Saving...',
        cancel: 'Cancel',
    },
};

export default function AccountForm({ account, accounts }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const isEdit = account !== null;
    const parentGroups = accounts.filter((candidate) => candidate.is_group);

    return (
        <>
            <Head title={isEdit ? t.metaTitleEdit : t.metaTitleCreate} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />

                    <PageHeader
                        backHref="/accounting"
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
                            action={isEdit ? `/accounting/accounts/${account.id}` : '/accounting/accounts'}
                            method={isEdit ? 'put' : 'post'}
                            noValidate
                            className="space-y-6"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <div className="grid gap-5 sm:grid-cols-2">
                                        <FormField
                                            label={t.codeLabel}
                                            name="code"
                                            type="text"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={account?.code ?? ''}
                                            placeholder={t.codePlaceholder}
                                            error={errors.code}
                                            autoFocus
                                        />

                                        <FormField
                                            label={t.nameLabel}
                                            name="name"
                                            type="text"
                                            defaultValue={account?.name ?? ''}
                                            placeholder={t.namePlaceholder}
                                            error={errors.name}
                                        />

                                        <FormField
                                            label={t.nameEnLabel}
                                            name="name_en"
                                            type="text"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={account?.name_en ?? ''}
                                            placeholder={t.nameEnPlaceholder}
                                            error={errors.name_en}
                                        />

                                        <SelectField
                                            label={t.kindLabel}
                                            name="kind"
                                            defaultValue={account?.kind ?? 'asset'}
                                            error={errors.kind}
                                            hint={<span className="text-xs text-muted">{t.kindHint}</span>}
                                        >
                                            {kinds.map((kind) => (
                                                <option key={kind} value={kind}>
                                                    {accountKindLabels[locale][kind]}
                                                </option>
                                            ))}
                                        </SelectField>
                                    </div>

                                    <SelectField
                                        label={t.parentLabel}
                                        name="parent_id"
                                        defaultValue={account?.parent_id ?? ''}
                                        error={errors.parent_id}
                                        hint={<span className="text-xs text-muted">{t.parentHint}</span>}
                                    >
                                        <option value="">{t.parentNone}</option>
                                        {parentGroups.map((parent) => (
                                            <option key={parent.id} value={parent.id}>
                                                {parent.code} — {accountDisplayName(parent, locale)}
                                            </option>
                                        ))}
                                    </SelectField>

                                    <div className="rounded-lg border border-divider bg-canvas px-4 py-4">
                                        <label className="flex items-start gap-3">
                                            <input
                                                type="checkbox"
                                                name="is_group"
                                                defaultChecked={account?.is_group ?? false}
                                                className="mt-0.5 h-4 w-4 shrink-0 rounded border-line accent-ink"
                                            />
                                            <span>
                                                <span className="block text-sm font-medium text-ink">
                                                    {t.groupLabel}
                                                </span>
                                                <span className="mt-0.5 block text-xs leading-5 text-muted">
                                                    {t.groupHint}
                                                </span>
                                            </span>
                                        </label>
                                        {errors.is_group && (
                                            <p role="alert" className="mt-2 text-xs font-medium text-red-600">
                                                {errors.is_group}
                                            </p>
                                        )}
                                    </div>

                                    <div className="flex flex-col-reverse gap-3 border-t border-divider pt-6 sm:flex-row sm:items-center sm:justify-end">
                                        <Link href="/accounting" className={secondaryButton}>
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
