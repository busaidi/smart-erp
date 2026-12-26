import type { Locale } from '../types';

type KindLabels = Record<Locale, Record<string, string>>;

export const entityKindLabels: KindLabels = {
    ar: { customer: 'عميل', supplier: 'مورد', both: 'عميل ومورد' },
    en: { customer: 'Customer', supplier: 'Supplier', both: 'Customer & supplier' },
};

export const accountKindLabels: KindLabels = {
    ar: {
        asset: 'أصول',
        liability: 'التزامات',
        equity: 'حقوق ملكية',
        revenue: 'إيرادات',
        expense: 'مصروفات',
    },
    en: {
        asset: 'Asset',
        liability: 'Liability',
        equity: 'Equity',
        revenue: 'Revenue',
        expense: 'Expense',
    },
};

export const entryKindLabels: KindLabels = {
    ar: { debit: 'مدين', credit: 'دائن' },
    en: { debit: 'Debit', credit: 'Credit' },
};

export const movementKindLabels: KindLabels = {
    ar: { in: 'إدخال', out: 'إخراج' },
    en: { in: 'Stock in', out: 'Stock out' },
};

export const salesStatusLabels: KindLabels = {
    ar: { draft: 'مسودة', confirmed: 'مؤكد', fulfilled: 'منفذ', cancelled: 'ملغى' },
    en: { draft: 'Draft', confirmed: 'Confirmed', fulfilled: 'Fulfilled', cancelled: 'Cancelled' },
};

export const purchaseStatusLabels: KindLabels = {
    ar: { draft: 'مسودة', ordered: 'معتمد', received: 'مستلم', cancelled: 'ملغى' },
    en: { draft: 'Draft', ordered: 'Ordered', received: 'Received', cancelled: 'Cancelled' },
};

export const stockStatusLabels: KindLabels = {
    ar: { in: 'متوفر', low: 'مخزون منخفض', out: 'نفد المخزون' },
    en: { in: 'In stock', low: 'Low stock', out: 'Out of stock' },
};

export function kindLabel(labels: KindLabels, locale: Locale, kind: string): string {
    return labels[locale][kind] ?? kind;
}

export function accountDisplayName(account: { name: string; name_en?: string | null }, locale: Locale): string {
    return locale === 'en' && account.name_en ? account.name_en : account.name;
}
