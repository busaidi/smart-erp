import { Form, Link } from '@inertiajs/react';

import FormField from '../../components/FormField';
import PrimaryButton from '../../components/PrimaryButton';
import { useLocale } from '../../i18n';
import AuthLayout from '../../layouts/AuthLayout';

interface Props {
    token: string;
    email: string;
}

const subtleLinkStyles =
    'font-medium text-ink underline decoration-ink/40 underline-offset-4 transition hover:text-ink';

const copy = {
    ar: {
        title: 'إعادة تعيين كلمة المرور',
        heading: 'اختر كلمة مرور جديدة',
        description: 'أدخل كلمة المرور الجديدة لحسابك أدناه.',
        email: 'البريد الإلكتروني',
        password: 'كلمة المرور الجديدة',
        passwordPlaceholder: '8 أحرف على الأقل',
        passwordConfirmation: 'تأكيد كلمة المرور الجديدة',
        passwordConfirmationPlaceholder: 'أعد كتابة كلمة المرور الجديدة',
        submitting: 'جارٍ إعادة التعيين…',
        submit: 'إعادة تعيين كلمة المرور',
        backToLogin: 'العودة لتسجيل الدخول',
    },
    en: {
        title: 'Reset password',
        heading: 'Choose a new password',
        description: 'Enter a new password for your account below.',
        email: 'Email address',
        password: 'New password',
        passwordPlaceholder: 'At least 8 characters',
        passwordConfirmation: 'Confirm new password',
        passwordConfirmationPlaceholder: 'Re-enter your new password',
        submitting: 'Resetting…',
        submit: 'Reset password',
        backToLogin: 'Back to log in',
    },
};

export default function ResetPassword({ token, email }: Props) {
    const t = copy[useLocale()];

    return (
        <AuthLayout title={t.title} heading={t.heading} description={t.description}>
            <Form
                action="/reset-password"
                method="post"
                noValidate
                resetOnSuccess={['password', 'password_confirmation']}
                className="space-y-5"
            >
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="token" value={token} />

                        <FormField
                            label={t.email}
                            name="email"
                            type="email"
                            autoComplete="username"
                            defaultValue={email}
                            readOnly
                            dir="ltr"
                            className="text-left"
                            error={errors.email}
                        />

                        <FormField
                            label={t.password}
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            placeholder={t.passwordPlaceholder}
                            error={errors.password}
                        />

                        <FormField
                            label={t.passwordConfirmation}
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                            placeholder={t.passwordConfirmationPlaceholder}
                            error={errors.password_confirmation}
                        />

                        {errors.token && (
                            <p role="alert" className="text-sm font-medium text-red-600">
                                {errors.token}
                            </p>
                        )}

                        <PrimaryButton disabled={processing}>{processing ? t.submitting : t.submit}</PrimaryButton>
                    </>
                )}
            </Form>

            <p className="mt-6 text-center text-sm text-muted">
                <Link href="/login" className={subtleLinkStyles}>
                    {t.backToLogin}
                </Link>
            </p>
        </AuthLayout>
    );
}
