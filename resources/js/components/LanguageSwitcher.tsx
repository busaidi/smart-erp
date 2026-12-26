import { router } from '@inertiajs/react';
import { useState } from 'react';
import { useLocale } from '../i18n';
import type { Locale } from '../types';
import { GlobeIcon } from './Icons';

const options = [
    { value: 'ar', label: 'العربية' },
    { value: 'en', label: 'English' },
] as const;

export default function LanguageSwitcher({ fullWidth = false }: { fullWidth?: boolean }) {
    const locale = useLocale();
    const [pending, setPending] = useState<Locale | null>(null);
    function switchTo(target: Locale) {
        if (pending || target === locale) return;
        setPending(target);
        router.post(
            '/locale',
            { locale: target },
            { preserveState: true, preserveScroll: true, onFinish: () => setPending(null) },
        );
    }

    return (
        <div
            role="group"
            aria-label={locale === 'ar' ? 'تغيير اللغة' : 'Change language'}
            aria-busy={pending !== null}
            className={`inline-flex items-center gap-0.5 rounded-md border border-line bg-soft p-0.5 ${fullWidth ? 'w-full' : ''}`}
        >
            <GlobeIcon className="mx-1.5 hidden size-3.5 text-muted sm:block" aria-hidden="true" />
            {options.map(({ value, label }) => (
                <button
                    type="button"
                    key={value}
                    lang={value}
                    dir={value === 'ar' ? 'rtl' : 'ltr'}
                    aria-pressed={locale === value}
                    disabled={pending !== null}
                    onClick={() => switchTo(value)}
                    className="min-h-9 flex-1 rounded-sm border border-transparent px-2 text-xs font-medium whitespace-nowrap text-body transition-colors hover:text-ink aria-pressed:border-line aria-pressed:bg-surface aria-pressed:text-ink aria-pressed:shadow-xs sm:min-h-7 sm:px-2.5 disabled:cursor-wait"
                >
                    {label}
                </button>
            ))}
        </div>
    );
}
