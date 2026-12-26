import type { Locale } from '../types';

const numberLocale = (locale: Locale) => (locale === 'ar' ? 'ar-EG-u-nu-latn' : 'en-US');

export const journalNumber = (id: number) => `JV-${String(id).padStart(4, '0')}`;

export function formatOmr(value: string, locale: Locale) {
    const [whole, fraction = ''] = value.split('.');
    const sign = whole.startsWith('-') ? '-' : '';
    return `${sign}${BigInt(whole.replace('-', '')).toLocaleString(numberLocale(locale))}.${fraction.padEnd(3, '0')}`;
}

export function formatAmount(value: string | number, locale: Locale): string {
    const number = typeof value === 'number' ? value : Number(value);

    if (!Number.isFinite(number)) {
        return String(value);
    }

    return number.toLocaleString(numberLocale(locale), {
        minimumFractionDigits: 3,
        maximumFractionDigits: 3,
    });
}

export function formatNumber(value: number, locale: Locale): string {
    if (!Number.isFinite(value)) {
        return String(value);
    }

    return value.toLocaleString(numberLocale(locale));
}

export function formatDate(value: string | null | undefined, locale: Locale): string {
    if (!value) {
        return '—';
    }

    const date = /^\d{4}-\d{2}-\d{2}$/.test(value) ? new Date(`${value}T00:00:00`) : new Date(value);

    if (Number.isNaN(date.getTime())) {
        return value;
    }

    return new Intl.DateTimeFormat(locale === 'ar' ? 'ar-EG-u-ca-gregory-nu-latn' : 'en-US', {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
    }).format(date);
}

export function formatDateTime(value: string | null | undefined, locale: Locale): string {
    if (!value) {
        return '—';
    }

    const date = new Date(value);

    if (Number.isNaN(date.getTime())) {
        return value;
    }

    return new Intl.DateTimeFormat(locale === 'ar' ? 'ar-EG-u-ca-gregory-nu-latn' : 'en-US', {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        hour: 'numeric',
        minute: '2-digit',
    }).format(date);
}
