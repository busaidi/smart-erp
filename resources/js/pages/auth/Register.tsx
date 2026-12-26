import { Form, Link } from '@inertiajs/react';

import FormField from '../../components/FormField';
import PrimaryButton from '../../components/PrimaryButton';
import { useLocale } from '../../i18n';
import AuthLayout from '../../layouts/AuthLayout';

const subtleLinkStyles =
    'font-medium text-ink underline decoration-ink/40 underline-offset-4 transition hover:text-ink';

const copy = {
    ar: {
        title: 'إنشاء حساب',
        heading: 'أنشئ حسابك الجديد',
        description: 'أدخل بياناتك أدناه وابدأ رحلتك معنا في دقيقة واحدة.',
        name: 'الاسم الكامل',
        namePlaceholder: 'اكتب اسمك الكامل',
        email: 'البريد الإلكتروني',
        password: 'كلمة المرور',
        passwordPlaceholder: '8 أحرف على الأقل',
        passwordConfirmation: 'تأكيد كلمة المرور',
        passwordConfirmationPlaceholder: 'أعد كتابة كلمة المرور',
        submitting: 'جارٍ إنشاء الحساب…',
        submit: 'إنشاء الحساب',
        haveAccount: 'لديك حساب بالفعل؟',
        login: 'تسجيل الدخول',
    },
    en: {
        title: 'Create account',
        heading: 'Create your new account',
        description: 'Enter your details below and start your journey with us in under a minute.',
        name: 'Full name',
        namePlaceholder: 'Enter your full name',
        email: 'Email address',
        password: 'Password',
        passwordPlaceholder: 'At least 8 characters',
        passwordConfirmation: 'Confirm password',
        passwordConfirmationPlaceholder: 'Re-enter your password',
        submitting: 'Creating account…',
        submit: 'Create account',
        haveAccount: 'Already have an account?',
        login: 'Log in',
    },
};

export default function Register() {
    const t = copy[useLocale()];

    return (
        <AuthLayout title={t.title} heading={t.heading} description={t.description}>
            <Form
                action="/register"
                method="post"
                noValidate
                resetOnSuccess={['password', 'password_confirmation']}
                className="space-y-5"
            >
                {({ errors, processing }) => (
                    <>
                        <FormField
                            label={t.name}
                            name="name"
                            type="text"
                            autoComplete="name"
                            placeholder={t.namePlaceholder}
                            error={errors.name}
                        />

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

                        <PrimaryButton disabled={processing}>{processing ? t.submitting : t.submit}</PrimaryButton>
                    </>
                )}
            </Form>

            <p className="mt-6 text-center text-sm text-muted">
                {t.haveAccount}{' '}
                <Link href="/login" className={subtleLinkStyles}>
                    {t.login}
                </Link>
            </p>
        </AuthLayout>
    );
}
