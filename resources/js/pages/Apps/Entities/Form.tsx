import { Form, Head, Link } from '@inertiajs/react';

import PageHeader from '../../../components/erp/PageHeader';
import { cardClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import { CheckIcon } from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import SelectField from '../../../components/SelectField';
import StatusBanner from '../../../components/StatusBanner';
import TextareaField from '../../../components/TextareaField';
import { entityKindLabels } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import type { Entity } from '../../../types/erp';

interface Props {
    entity: Entity | null;
    attached?: boolean;
    credit_limit?: string | null;
}

const kinds = ['customer', 'supplier', 'both'] as const;

const copy = {
    ar: {
        metaTitleCreate: 'إضافة جهة',
        metaTitleEdit: 'تعديل جهة',
        eyebrowCreate: 'إضافة جهة جديدة',
        eyebrowEdit: 'تعديل بيانات الجهة',
        titleCreate: 'إضافة جهة',
        titleEdit: 'تعديل جهة',
        description: 'أدخل بيانات الجهة الأساسية ثم احفظها لتظهر في سجل الجهات.',
        backLabel: 'العودة إلى الجهات',
        sectionTitle: 'بيانات الجهة',
        sectionSubtitle: 'الحقول الاختيارية يمكن تركها فارغة.',
        nameLabel: 'اسم الجهة',
        namePlaceholder: 'مثال: شركة النور للتجارة',
        kindLabel: 'نوع الجهة',
        kindHint: 'عميل، مورد، أو كليهما',
        phoneLabel: 'رقم الهاتف',
        phonePlaceholder: '+966 5X XXX XXXX',
        emailLabel: 'البريد الإلكتروني',
        emailPlaceholder: 'info@example.com',
        addressLabel: 'العنوان',
        addressPlaceholder: 'المدينة، الحي، الشارع',
        notesLabel: 'ملاحظات',
        notesPlaceholder: 'أي تفاصيل إضافية عن الجهة...',
        optional: 'اختياري',
        saveCreate: 'إضافة الجهة',
        saveEdit: 'حفظ التعديلات',
        saving: 'جارٍ الحفظ...',
        cancel: 'إلغاء',
    },
    en: {
        metaTitleCreate: 'Add Entity',
        metaTitleEdit: 'Edit Entity',
        eyebrowCreate: 'New entity',
        eyebrowEdit: 'Edit entity details',
        titleCreate: 'Add Entity',
        titleEdit: 'Edit Entity',
        description: 'Enter the entity’s basic details and save them to the entities register.',
        backLabel: 'Back to entities',
        sectionTitle: 'Entity details',
        sectionSubtitle: 'Optional fields can be left blank.',
        nameLabel: 'Entity name',
        namePlaceholder: 'e.g. Al Noor Trading Co.',
        kindLabel: 'Entity type',
        kindHint: 'Customer, supplier, or both',
        phoneLabel: 'Phone number',
        phonePlaceholder: '+966 5X XXX XXXX',
        emailLabel: 'Email address',
        emailPlaceholder: 'info@example.com',
        addressLabel: 'Address',
        addressPlaceholder: 'City, district, street',
        notesLabel: 'Notes',
        notesPlaceholder: 'Any additional details about this entity...',
        optional: 'Optional',
        saveCreate: 'Add entity',
        saveEdit: 'Save changes',
        saving: 'Saving...',
        cancel: 'Cancel',
    },
};

export default function EntityForm({ entity, attached, credit_limit }: Props) {
    const locale = useLocale();
    const ar = locale === 'ar';
    const t = copy[locale];
    const isEdit = entity !== null;

    return (
        <>
            <Head title={isEdit ? t.metaTitleEdit : t.metaTitleCreate} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />

                    <PageHeader
                        backHref="/entities"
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
                            action={isEdit ? `/entities/${entity.id}` : '/entities'}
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
                                            defaultValue={entity?.name ?? ''}
                                            placeholder={t.namePlaceholder}
                                            autoComplete="organization"
                                            error={errors.name}
                                            autoFocus
                                        />

                                        <SelectField
                                            label={t.kindLabel}
                                            name="kind"
                                            defaultValue={entity?.kind ?? 'customer'}
                                            error={errors.kind}
                                            hint={<span className="text-xs text-muted">{t.kindHint}</span>}
                                        >
                                            {kinds.map((kind) => (
                                                <option key={kind} value={kind}>
                                                    {entityKindLabels[locale][kind]}
                                                </option>
                                            ))}
                                        </SelectField>

                                        <FormField
                                            label={ar ? 'رمز الجهة' : 'Entity code'}
                                            name="code"
                                            defaultValue={entity?.code ?? ''}
                                            error={errors.code}
                                        />
                                        <FormField
                                            label={ar ? 'الرقم الضريبي' : 'Tax number'}
                                            name="tax_number"
                                            defaultValue={entity?.tax_number ?? ''}
                                            error={errors.tax_number}
                                        />
                                        <FormField
                                            label={ar ? 'مهلة السداد بالأيام' : 'Payment terms (days)'}
                                            name="payment_days"
                                            type="number"
                                            min={0}
                                            defaultValue={entity?.payment_days ?? 0}
                                            error={errors.payment_days}
                                        />
                                        <FormField
                                            label={
                                                ar
                                                    ? 'حد الائتمان بالريال (تنبيه فقط)'
                                                    : 'Credit limit in OMR (warning only)'
                                            }
                                            name="credit_limit"
                                            inputMode="decimal"
                                            defaultValue={credit_limit ?? ''}
                                            error={errors.credit_limit}
                                        />
                                        <FormField
                                            label={ar ? 'عنوان التسليم' : 'Shipping address'}
                                            name="shipping_address"
                                            defaultValue={entity?.shipping_address ?? ''}
                                            error={errors.shipping_address}
                                        />
                                        <label className="grid gap-2 text-sm">
                                            {ar
                                                ? 'مرفق خاص بالجهة (حتى 5 ميغابايت)'
                                                : 'Private attachment (up to 5 MB)'}
                                            <input type="file" name="attachment" accept=".pdf,.png,.jpg,.jpeg" />
                                            {errors.attachment}
                                            {attached && entity && (
                                                <a href={`/entities/${entity.id}/attachment`} className="underline">
                                                    {ar ? 'تحميل المرفق الحالي' : 'Download current attachment'}
                                                </a>
                                            )}
                                        </label>
                                        <FormField
                                            label={t.phoneLabel}
                                            name="phone"
                                            type="tel"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={entity?.phone ?? ''}
                                            placeholder={t.phonePlaceholder}
                                            autoComplete="tel"
                                            error={errors.phone}
                                            hint={<span className="text-xs text-muted">{t.optional}</span>}
                                        />

                                        <FormField
                                            label={t.emailLabel}
                                            name="email"
                                            type="email"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={entity?.email ?? ''}
                                            placeholder={t.emailPlaceholder}
                                            autoComplete="email"
                                            error={errors.email}
                                            hint={<span className="text-xs text-muted">{t.optional}</span>}
                                        />
                                    </div>

                                    <FormField
                                        label={t.addressLabel}
                                        name="address"
                                        type="text"
                                        defaultValue={entity?.address ?? ''}
                                        placeholder={t.addressPlaceholder}
                                        autoComplete="street-address"
                                        error={errors.address}
                                        hint={<span className="text-xs text-muted">{t.optional}</span>}
                                    />

                                    <TextareaField
                                        label={t.notesLabel}
                                        name="notes"
                                        rows={4}
                                        defaultValue={entity?.notes ?? ''}
                                        placeholder={t.notesPlaceholder}
                                        error={errors.notes}
                                        hint={<span className="text-xs text-muted">{t.optional}</span>}
                                    />

                                    <div className="flex flex-col-reverse gap-3 border-t border-divider pt-6 sm:flex-row sm:items-center sm:justify-end">
                                        <Link href="/entities" className={secondaryButton}>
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
