import { Form, Link } from '@inertiajs/react';

import FormField from '../../components/FormField';
import PrimaryButton from '../../components/PrimaryButton';
import { useLocale } from '../../i18n';
import AuthLayout from '../../layouts/AuthLayout';

const subtleLinkStyles =
    'font-medium text-ink underline decoration-ink/40 underline-offset-4 transition hover:text-ink';

const copy = {
    ar: {
        title: 'استعادة كلمة المرور',
        heading: 'نسيت كلمة المرور؟',
        description: 'أدخل بريدك الإلكتروني وسنرسل إليك رابطاً لتعيين كلمة مرور جديدة.',
        email: 'البريد الإلكتروني',
        submitting: 'جارٍ إرسال الرابط…',
        submit: 'إرسال رابط إعادة التعيين',
        remembered: 'تذكرت كلمة المرور؟',
        backToLogin: 'العودة لتسجيل الدخول',
    },
    en: {
        title: 'Reset password',
        heading: 'Forgot your password?',
        description: "Enter your email address and we'll send you a link to set a new password.",
        email: 'Email address',
        submitting: 'Sending link…',
        submit: 'Send reset link',
        remembered: 'Remembered your password?',
        backToLogin: 'Back to log in',
    },
};

export default function ForgotPassword() {
    const t = copy[useLocale()];

    return (
        <AuthLayout title={t.title} heading={t.heading} description={t.description}>
            <Form action="/forgot-password" method="post" noValidate className="space-y-5">
                {({ errors, processing }) => (
                    <>
                        <FormField
                            label={t.email}
                            name="email"
                            type="email"
                            autoComplete="email"
                            placeholder="name@example.com"
                            dir="ltr"
                            className="text-left"
                            error={errors.email}
                        />

                        <PrimaryButton disabled={processing}>{processing ? t.submitting : t.submit}</PrimaryButton>
                    </>
                )}
            </Form>

            <p className="mt-6 text-center text-sm text-muted">
                {t.remembered}{' '}
                <Link href="/login" className={subtleLinkStyles}>
                    {t.backToLogin}
                </Link>
            </p>
        </AuthLayout>
    );
}
