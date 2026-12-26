import { primaryButton } from '../../components/public/buttons';
import { Link } from '@inertiajs/react';

import { useLocale } from '../../i18n';
import AuthLayout from '../../layouts/AuthLayout';

const copy = {
    ar: {
        title: 'انتهت صلاحية الرابط',
        heading: 'رابط إعادة التعيين لم يعد صالحاً',
        description: 'تنتهي صلاحية روابط إعادة تعيين كلمة المرور بعد 60 دقيقة، ويمكن استخدامها مرة واحدة فقط.',
        requestNew: 'اطلب رابطاً جديداً',
        backToLogin: 'العودة لتسجيل الدخول',
    },
    en: {
        title: 'Link expired',
        heading: 'This reset link is no longer valid',
        description: 'Password reset links expire after 60 minutes and can only be used once.',
        requestNew: 'Request a new link',
        backToLogin: 'Back to log in',
    },
};

export default function ResetLinkExpired() {
    const t = copy[useLocale()];

    return (
        <AuthLayout title={t.title} heading={t.heading} description={t.description}>
            <div className="space-y-4">
                <Link href="/forgot-password" className={`${primaryButton} w-full`}>
                    {t.requestNew}
                </Link>

                <p className="text-center text-sm text-muted">
                    <Link
                        href="/login"
                        className="font-medium text-ink underline decoration-ink/40 underline-offset-4 transition hover:text-ink"
                    >
                        {t.backToLogin}
                    </Link>
                </p>
            </div>
        </AuthLayout>
    );
}
