import { Form, Head, usePage } from '@inertiajs/react';
import OrderLines from '../../../components/erp/OrderLines';
import { LinkForModule as Link } from '../../../components/erp/AccessLink';

import PageHeader from '../../../components/erp/PageHeader';
import { cardClass } from '../../../components/erp/styles';
import FormField from '../../../components/FormField';
import { BuildingIcon, CheckIcon, PlusIcon } from '../../../components/Icons';
import { primaryButton, secondaryButton } from '../../../components/public/buttons';
import SelectField from '../../../components/SelectField';
import StatusBanner from '../../../components/StatusBanner';
import TextareaField from '../../../components/TextareaField';
import { entityKindLabels, kindLabel } from '../../../content/erp';
import { useLocale } from '../../../i18n';
import PublicLayout from '../../../layouts/PublicLayout';
import type { Entity, SalesOrder } from '../../../types/erp';

interface Props {
    order: SalesOrder | null;
    customers: Entity[];
    numbering: string;
    suggested_number?: string;
}

const copy = {
    ar: {
        metaTitleCreate: 'إنشاء أمر بيع',
        metaTitleEdit: 'تعديل أمر بيع',
        eyebrowCreate: 'أمر بيع جديد',
        eyebrowEdit: 'تعديل بيانات أمر البيع',
        titleCreate: 'إنشاء أمر بيع',
        titleEdit: 'تعديل أمر بيع',
        description: 'اختر العميل وأضف المواد ثم راجع الإجمالي واحفظ المسودة.',
        backLabel: 'العودة إلى المبيعات',
        sectionTitle: 'بيانات أمر البيع',
        sectionSubtitle: 'الحقول الاختيارية يمكن تركها فارغة.',
        customerLabel: 'العميل',
        customerHint: 'اختر العميل صاحب أمر البيع',
        orderNumberLabel: 'رقم الطلب',
        orderNumberPlaceholder: 'SO-0001',
        orderDateLabel: 'تاريخ الطلب',
        notesLabel: 'ملاحظات',
        notesPlaceholder: 'شروط الدفع أو تفاصيل التسليم...',
        optional: 'اختياري',
        noCustomersTitle: 'لا يوجد عملاء بعد',
        noCustomersText: 'قبل إنشاء أمر بيع، أضف عميلاً واحداً على الأقل في سجل الجهات.',
        addCustomer: 'إضافة جهة',
        saveCreate: 'إنشاء أمر البيع',
        saveEdit: 'حفظ التعديلات',
        saving: 'جارٍ الحفظ...',
        cancel: 'إلغاء',
    },
    en: {
        metaTitleCreate: 'New Sales Order',
        metaTitleEdit: 'Edit Sales Order',
        eyebrowCreate: 'New sales order',
        eyebrowEdit: 'Edit sales order details',
        titleCreate: 'New Sales Order',
        titleEdit: 'Edit Sales Order',
        description: 'Choose a customer, add items and check totals before saving the draft.',
        backLabel: 'Back to sales',
        sectionTitle: 'Sales order details',
        sectionSubtitle: 'Optional fields can be left blank.',
        customerLabel: 'Customer',
        customerHint: 'Choose the customer for this sales order',
        orderNumberLabel: 'Order number',
        orderNumberPlaceholder: 'SO-0001',
        orderDateLabel: 'Order date',
        notesLabel: 'Notes',
        notesPlaceholder: 'Payment terms or delivery details...',
        optional: 'Optional',
        noCustomersTitle: 'No customers yet',
        noCustomersText: 'Before creating a sales order, add at least one customer to the entities register.',
        addCustomer: 'Add entity',
        saveCreate: 'Create sales order',
        saveEdit: 'Save changes',
        saving: 'Saving...',
        cancel: 'Cancel',
    },
};

export default function SalesForm({ order, customers, suggested_number, numbering }: Props) {
    const locale = useLocale();
    const t = copy[locale];
    const isEdit = order !== null;
    const today = usePage<{ editor: { today: string } }>().props.editor.today;

    return (
        <>
            <Head title={isEdit ? t.metaTitleEdit : t.metaTitleCreate} />

            <PublicLayout workspace>
                <section className="page-container py-7 sm:py-10">
                    <StatusBanner />

                    <PageHeader
                        backHref={isEdit ? `/sales/${order.id}` : '/sales'}
                        backLabel={t.backLabel}
                        eyebrow={isEdit ? t.eyebrowEdit : t.eyebrowCreate}
                        title={isEdit ? t.titleEdit : t.titleCreate}
                        description={t.description}
                    />

                    {customers.length === 0 ? (
                        <div className={`${cardClass} mt-8 flex flex-col items-center px-6 py-12 text-center`}>
                            <span className="flex h-14 w-14 items-center justify-center rounded-lg bg-ink/10 text-ink">
                                <BuildingIcon className="h-6 w-6" />
                            </span>
                            <h2 className="mt-4 text-base font-semibold text-ink">{t.noCustomersTitle}</h2>
                            <p className="mt-1.5 max-w-md text-sm leading-7 text-muted">{t.noCustomersText}</p>
                            <Link href="/entities/create" className={`${primaryButton} mt-5`}>
                                <PlusIcon className="h-4 w-4" />
                                {t.addCustomer}
                            </Link>
                        </div>
                    ) : (
                        <div className={`${cardClass} mt-6 p-5 sm:p-7`}>
                            <div className="mb-6">
                                <h2 className="text-base font-semibold text-ink">{t.sectionTitle}</h2>
                                <p className="mt-1 text-xs font-medium text-muted">{t.sectionSubtitle}</p>
                            </div>

                            <Form
                                action={isEdit ? `/sales/${order.id}` : '/sales'}
                                method={isEdit ? 'put' : 'post'}
                                className="space-y-6"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <div className="grid gap-5 sm:grid-cols-2">
                                            <SelectField
                                                label={t.customerLabel}
                                                name="entity_id"
                                                defaultValue={order?.entity_id ?? customers[0].id}
                                                error={errors.entity_id}
                                                hint={<span className="text-xs text-muted">{t.customerHint}</span>}
                                            >
                                                {customers.map((customer) => (
                                                    <option key={customer.id} value={customer.id}>
                                                        {customer.name} —{' '}
                                                        {kindLabel(entityKindLabels, locale, customer.kind)}
                                                    </option>
                                                ))}
                                            </SelectField>

                                            <FormField
                                                label={t.orderNumberLabel}
                                                name="order_number"
                                                readOnly={numbering !== 'optional'}
                                                type="text"
                                                dir="ltr"
                                                className="text-left"
                                                defaultValue={order?.order_number ?? 'AUTO'}
                                                hint={
                                                    numbering === 'branch_year' && !order
                                                        ? locale === 'ar'
                                                            ? 'أضف بندًا واحدًا على الأقل. يُحدّد الرقم من فرع مستودعات البنود وسنة الطلب. استخدم فرعًا واحدًا.'
                                                            : 'Add at least one line. The number uses the order year and warehouse branch. Use a single branch.'
                                                        : numbering !== 'optional'
                                                          ? locale === 'ar'
                                                              ? 'الرقم يُعيّن تلقائيًا عند الإنشاء.'
                                                              : 'Number assigned automatically on creation.'
                                                          : !order &&
                                                            (locale === 'ar'
                                                                ? 'اترك AUTO للترقيم التلقائي عند الحفظ أو أدخل رقمًا يدويًا.'
                                                                : 'Keep AUTO to number on save, or enter a manual number.')
                                                }
                                                placeholder={suggested_number ?? t.orderNumberPlaceholder}
                                                error={errors.order_number}
                                                autoFocus
                                            />

                                            <FormField
                                                label={t.orderDateLabel}
                                                name="order_date"
                                                type="date"
                                                dir="ltr"
                                                className="text-left"
                                                defaultValue={order?.order_date ?? today}
                                                error={errors.order_date}
                                            />
                                        </div>

                                        <OrderLines
                                            sale
                                            party={order?.entity_id ?? customers[0].id}
                                            date={order?.order_date}
                                        />
                                        <TextareaField
                                            label={t.notesLabel}
                                            name="notes"
                                            rows={4}
                                            defaultValue={order?.notes ?? ''}
                                            placeholder={t.notesPlaceholder}
                                            error={errors.notes}
                                            hint={<span className="text-xs text-muted">{t.optional}</span>}
                                        />

                                        <div className="flex flex-col-reverse gap-3 border-t border-divider pt-6 sm:flex-row sm:items-center sm:justify-end">
                                            <Link
                                                href={isEdit ? `/sales/${order.id}` : '/sales'}
                                                className={secondaryButton}
                                            >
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
                    )}
                </section>
            </PublicLayout>
        </>
    );
}
