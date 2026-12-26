import { Head } from '@inertiajs/react';
import StarterCard from '../components/StarterCard';
import { primaryButton } from '../components/public/buttons';
import { useDocumentLocale } from '../i18n';
import type { Locale } from '../types';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

const messages: Record<Locale, Record<number, { title: string; description: string }>> = {
    ar: {
        403: {
            title: 'غير مصرح لك بالوصول',
            description: 'ليست لديك صلاحية لعرض هذه الصفحة.',
        },
        404: {
            title: 'الصفحة غير موجودة',
            description: 'عذراً، الصفحة التي تبحث عنها غير موجودة أو تم نقلها.',
        },
        419: {
            title: 'انتهت صلاحية الجلسة',
            description: 'يرجى تحديث الصفحة والمحاولة مرة أخرى.',
        },
        429: {
            title: 'محاولات كثيرة جداً',
            description: 'يرجى الانتظار قليلاً ثم المحاولة مرة أخرى.',
        },
        500: {
            title: 'خطأ في الخادم',
            description: 'حدث خطأ غير متوقع من جهتنا، ونعمل على إصلاحه بأسرع وقت.',
        },
        503: {
            title: 'الخدمة غير متاحة مؤقتاً',
            description: 'نجري بعض أعمال الصيانة وسنعود إليك قريباً.',
        },
    },
    en: {
        403: {
            title: 'You are not authorized to access this page',
            description: "You don't have permission to view this page.",
        },
        404: {
            title: 'Page not found',
            description: "Sorry, the page you're looking for doesn't exist or has been moved.",
        },
        419: {
            title: 'Session expired',
            description: 'Please refresh the page and try again.',
        },
        429: {
            title: 'Too many attempts',
            description: 'Please wait a moment and try again.',
        },
        500: {
            title: 'Server error',
            description: 'An unexpected error occurred on our side, and we are working to fix it as soon as possible.',
        },
        503: {
            title: 'Service temporarily unavailable',
            description: 'We are performing some maintenance and will be back shortly.',
        },
    },
};

const copy = {
    ar: {
        badge: 'حدث خطأ',
        fallbackTitle: 'تعذّر إتمام الطلب',
        home: 'العودة للرئيسية',
        contact: 'تواصل معنا',
    },
    en: {
        badge: 'Something went wrong',
        fallbackTitle: 'Unable to complete the request',
        home: 'Back to home',
        contact: 'Contact us',
    },
};

export default function Error({ error }: Props) {
    const locale = useDocumentLocale();
    const t = copy[locale];
    const translated = messages[locale][error.status];

    const title = translated?.title ?? t.fallbackTitle;
    return (
        <main className="flex min-h-svh items-center justify-center bg-canvas p-6 text-ink">
            <Head title={title} />
            <StarterCard form>
                <p className="mb-6 flex items-center gap-3 text-muted">
                    <span className="text-lg font-medium text-ink">{error.status}</span>
                    <span className="h-px w-5 bg-line" />
                    {t.badge}
                </p>
                <h1 className="text-2xl leading-snug font-semibold tracking-tight">{title}</h1>
                <p className="mt-3 text-sm leading-6 text-muted">{translated?.description ?? error.message}</p>
                <div className="mt-7 flex flex-wrap items-center gap-5">
                    <a href="/" className={primaryButton}>
                        {t.home}
                    </a>
                    <a href="/contact" className="text-sm underline underline-offset-4">
                        {t.contact}
                    </a>
                </div>
            </StarterCard>
        </main>
    );
}
