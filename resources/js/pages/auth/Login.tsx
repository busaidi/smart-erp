import { Form, Link } from '@inertiajs/react';

import FormField from '../../components/FormField';
import PrimaryButton from '../../components/PrimaryButton';
import { useLocale } from '../../i18n';
import AuthLayout from '../../layouts/AuthLayout';

const subtleLinkStyles =
    'font-medium text-ink underline decoration-ink/40 underline-offset-4 transition hover:text-ink';

const copy = {
    ar: {
        title: 'تسجيل الدخول',
        heading: 'مرحباً بعودتك',
        description: 'أدخل بريدك الإلكتروني وكلمة المرور للدخول إلى حسابك.',
        email: 'البريد الإلكتروني',
        password: 'كلمة المرور',
        passwordPlaceholder: 'أدخل كلمة المرور',
        forgot: 'نسيت كلمة المرور؟',
        remember: 'تذكرني',
        submitting: 'جارٍ تسجيل الدخول…',
        submit: 'تسجيل الدخول',
        noAccount: 'ليس لديك حساب؟',
        register: 'أنشئ حساباً جديداً',
    },
    en: {
        title: 'Log in',
        heading: 'Welcome back',
        description: 'Enter your email address and password to sign in to your account.',
        email: 'Email address',
        password: 'Password',
        passwordPlaceholder: 'Enter your password',
        forgot: 'Forgot your password?',
        remember: 'Remember me',
        submitting: 'Signing in…',
        submit: 'Log in',
        noAccount: "Don't have an account?",
        register: 'Create a new account',
    },
};

export default function Login() {
    const locale = useLocale();
    const t = copy[locale];

    return (
        <AuthLayout title={t.title} heading={t.heading} description={t.description}>
            <Form action="/login" method="post" noValidate resetOnSuccess={['password', 'token']} className="space-y-5">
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

                        <FormField
                            label={t.password}
                            name="password"
                            type="password"
                            autoComplete="current-password"
                            placeholder={t.passwordPlaceholder}
                            error={errors.password}
                            hint={
                                <Link
                                    href="/forgot-password"
                                    className="text-xs font-medium text-muted underline underline-offset-4 transition hover:text-ink"
                                >
                                    {t.forgot}
                                </Link>
                            }
                        />

                        <FormField
                            label={
                                locale === 'ar'
                                    ? 'رمز المصادقة أو الاسترداد (إن كان مفعّلًا)'
                                    : 'Authenticator or recovery code (if enabled)'
                            }
                            name="token"
                            type="password"
                            autoComplete="one-time-code"
                            dir="ltr"
                            error={errors.token}
                        />
                        <label className="flex w-fit cursor-pointer items-center gap-2.5 text-sm font-medium text-muted">
                            <input
                                type="checkbox"
                                name="remember"
                                value="1"
                                className="h-4 w-4 rounded border-line accent-ink"
                            />
                            {t.remember}
                        </label>

                        <PrimaryButton disabled={processing}>{processing ? t.submitting : t.submit}</PrimaryButton>
                    </>
                )}
            </Form>

            <p className="mt-6 text-center text-sm text-muted">
                {t.noAccount}{' '}
                <Link href="/register" className={subtleLinkStyles}>
                    {t.register}
                </Link>
            </p>
        </AuthLayout>
    );
}
