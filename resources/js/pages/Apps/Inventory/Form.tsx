import { Form, Head, Link } from '@inertiajs/react';
import MaterialFields from '../../../components/erp/MaterialFields';

import PageHeader from '../../../components/erp/PageHeader';
import { cardClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import { CheckIcon } from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import StatusBanner from '../../../components/StatusBanner';
import TextareaField from '../../../components/TextareaField';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import type { InventoryItem } from '../../../types/erp';

interface Props {
    item: InventoryItem | null;
}

const copy = {
    ar: {
        metaTitleCreate: 'إضافة صنف',
        metaTitleEdit: 'تعديل صنف',
        eyebrowCreate: 'إضافة صنف جديد',
        eyebrowEdit: 'تعديل بيانات الصنف',
        titleCreate: 'إضافة صنف',
        titleEdit: 'تعديل صنف',
        description: 'أدخل بيانات الصنف الأساسية: الاسم والوحدة والكمية والتكلفة وحد إعادة الطلب.',
        backLabel: 'العودة إلى المخزون',
        sectionTitle: 'بيانات الصنف',
        sectionSubtitle: 'الحقول الاختيارية يمكن تركها فارغة.',
        nameLabel: 'اسم الصنف',
        namePlaceholder: 'مثال: ورق طباعة A4',
        skuLabel: 'رمز الصنف (SKU)',
        skuPlaceholder: 'PAP-A4',
        unitLabel: 'وحدة القياس',
        unitPlaceholder: 'مثال: رزمة، قطعة، كيلو',
        quantityLabel: 'الكمية',
        quantityHint: 'يمكن تعديلها لاحقاً عبر حركات المخزون',
        unitCostLabel: 'تكلفة الوحدة',
        unitCostPlaceholder: '0.000',
        reorderLabel: 'حد إعادة الطلب',
        reorderHint: 'عند الوصول لهذه الكمية يظهر تنبيه مخزون منخفض',
        notesLabel: 'ملاحظات',
        notesPlaceholder: 'مواصفات إضافية أو تفاصيل التخزين...',
        optional: 'اختياري',
        saveCreate: 'إضافة الصنف',
        saveEdit: 'حفظ التعديلات',
        saving: 'جارٍ الحفظ...',
        cancel: 'إلغاء',
    },
    en: {
        metaTitleCreate: 'Add Item',
        metaTitleEdit: 'Edit Item',
        eyebrowCreate: 'New inventory item',
        eyebrowEdit: 'Edit item details',
        titleCreate: 'Add Item',
        titleEdit: 'Edit Item',
        description: 'Enter the item’s basic details: name, unit, quantity, cost and reorder level.',
        backLabel: 'Back to inventory',
        sectionTitle: 'Item details',
        sectionSubtitle: 'Optional fields can be left blank.',
        nameLabel: 'Item name',
        namePlaceholder: 'e.g. A4 printing paper',
        skuLabel: 'SKU',
        skuPlaceholder: 'PAP-A4',
        unitLabel: 'Unit of measure',
        unitPlaceholder: 'e.g. Pack, piece, kg',
        quantityLabel: 'Quantity',
        quantityHint: 'You can also adjust it later through stock movements',
        unitCostLabel: 'Unit cost',
        unitCostPlaceholder: '0.000',
        reorderLabel: 'Reorder level',
        reorderHint: 'A low-stock warning appears when quantity reaches this level',
        notesLabel: 'Notes',
        notesPlaceholder: 'Extra specifications or storage details...',
        optional: 'Optional',
        saveCreate: 'Add item',
        saveEdit: 'Save changes',
        saving: 'Saving...',
        cancel: 'Cancel',
    },
};

export default function InventoryForm({ item }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const isEdit = item !== null;

    return (
        <>
            <Head title={isEdit ? t.metaTitleEdit : t.metaTitleCreate} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />

                    <PageHeader
                        backHref="/inventory"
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
                            action={isEdit ? `/inventory/${item.id}` : '/inventory'}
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
                                            defaultValue={item?.name ?? ''}
                                            placeholder={t.namePlaceholder}
                                            error={errors.name}
                                            autoFocus
                                        />

                                        <FormField
                                            label={t.skuLabel}
                                            name="sku"
                                            type="text"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={item?.sku ?? ''}
                                            placeholder={t.skuPlaceholder}
                                            error={errors.sku}
                                            hint={<span className="text-xs text-muted">{t.optional}</span>}
                                        />

                                        <FormField
                                            label={locale === 'ar' ? 'الباركود' : 'Barcode'}
                                            name="barcode"
                                            defaultValue={item?.barcode ?? ''}
                                            error={errors.barcode}
                                        />
                                        <FormField
                                            label={locale === 'ar' ? 'التصنيف' : 'Category'}
                                            name="category"
                                            defaultValue={item?.category ?? ''}
                                            error={errors.category}
                                        />
                                        {!item && (
                                            <label className="grid gap-2 text-sm">
                                                {locale === 'ar'
                                                    ? 'نوع التتبّع (ابدأ برصيد صفر للدفعات والتسلسل)'
                                                    : 'Tracking (start at zero for batches and serials)'}
                                                <select
                                                    name="tracking"
                                                    className="rounded-md border border-line bg-surface p-3"
                                                >
                                                    <option value="plain">
                                                        {locale === 'ar' ? 'عادي' : 'Standard'}
                                                    </option>
                                                    <option value="batch">
                                                        {locale === 'ar' ? 'دفعات وصلاحية' : 'Batch and expiry'}
                                                    </option>
                                                    <option value="serial">
                                                        {locale === 'ar' ? 'تسلسلي' : 'Serial'}
                                                    </option>
                                                </select>
                                            </label>
                                        )}
                                        <FormField
                                            label={locale === 'ar' ? 'وحدة بديلة (مثلاً كغ)' : 'Alternate unit (e.g. kg)'}
                                            name="pack_unit"
                                            defaultValue={item?.pack_unit ?? ''}
                                            error={errors.pack_unit}
                                        />
                                        <FormField
                                            label={
                                                locale === 'ar'
                                                    ? 'عدد الوحدات الأساسية فيها (مثلاً 1000 غرام)'
                                                    : 'Base units per alternate unit (e.g. 1000 grams)'
                                            }
                                            name="pack_size"
                                            type="number"
                                            min={1}
                                            defaultValue={item?.pack_size ?? 1}
                                            error={errors.pack_size}
                                        />
                                        <FormField
                                            label={t.unitLabel}
                                            name="unit"
                                            readOnly={!!item?.quantity}
                                            type="text"
                                            defaultValue={item?.unit ?? ''}
                                            placeholder={t.unitPlaceholder}
                                            error={errors.unit}
                                        />

                                        <FormField
                                            label={t.quantityLabel}
                                            readOnly={isEdit}
                                            name="quantity"
                                            type="number"
                                            min={0}
                                            step={1}
                                            inputMode="numeric"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={item?.quantity ?? 0}
                                            error={errors.quantity}
                                            hint={<span className="text-xs text-muted">{t.quantityHint}</span>}
                                        />

                                        <FormField
                                            label={t.unitCostLabel}
                                            name="unit_cost"
                                            readOnly={!!item?.quantity}
                                            type="text"
                                            inputMode="decimal"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={item?.unit_cost ?? ''}
                                            placeholder={t.unitCostPlaceholder}
                                            error={errors.unit_cost}
                                        />

                                        <FormField
                                            label={t.reorderLabel}
                                            name="reorder_level"
                                            type="number"
                                            min={0}
                                            step={1}
                                            inputMode="numeric"
                                            dir="ltr"
                                            className="text-left"
                                            defaultValue={item?.reorder_level ?? 0}
                                            error={errors.reorder_level}
                                            hint={<span className="text-xs text-muted">{t.reorderHint}</span>}
                                        />
                                    </div>

                                    <MaterialFields creating={!item} />
                                    {errors.data && (
                                        <p className="text-sm text-red-700" role="alert">
                                            {errors.data}
                                        </p>
                                    )}
                                    <TextareaField
                                        label={t.notesLabel}
                                        name="notes"
                                        rows={4}
                                        defaultValue={item?.notes ?? ''}
                                        placeholder={t.notesPlaceholder}
                                        error={errors.notes}
                                        hint={<span className="text-xs text-muted">{t.optional}</span>}
                                    />

                                    <div className="flex flex-col-reverse gap-3 border-t border-divider pt-6 sm:flex-row sm:items-center sm:justify-end">
                                        <Link href="/inventory" className={secondaryButton}>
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
