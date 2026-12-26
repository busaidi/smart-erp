import { Link, usePage } from '@inertiajs/react';
import { useLocale } from '../i18n';
import type { SharedProps } from '../types';

export default function Logo({ tone = 'dark', className = '' }: { tone?: 'light' | 'dark'; className?: string }) {
    const locale = useLocale();
    const { name } = usePage<SharedProps>().props;
    return (
        <Link
            href="/"
            dir="ltr"
            aria-label={`${name} — ${locale === 'ar' ? 'الصفحة الرئيسية' : 'Home'}`}
            className={`inline-flex shrink-0 text-[22px] leading-none font-bold tracking-tight whitespace-nowrap ${tone === 'light' ? 'text-white' : 'text-ink'} ${className}`}
        >
            {name}
        </Link>
    );
}
