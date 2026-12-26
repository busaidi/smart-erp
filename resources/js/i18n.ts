import { usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import type { Locale, SharedProps } from './types';

export function useLocale(): Locale {
    const { locale } = usePage<SharedProps>().props;

    return locale === 'en' ? 'en' : 'ar';
}

export function useDocumentLocale(): Locale {
    const locale = useLocale();

    useEffect(() => {
        const root = document.documentElement;

        root.lang = locale;
        root.dir = locale === 'ar' ? 'rtl' : 'ltr';
    }, [locale]);

    return locale;
}
