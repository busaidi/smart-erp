import { Form, Link } from '@inertiajs/react';
import FormField from '../../components/FormField';
import PrimaryButton from '../../components/PrimaryButton';
import { useLocale } from '../../i18n';
import AuthLayout from '../../layouts/AuthLayout';

export default function TwoFactorChallenge() {
    const ar = useLocale() === 'ar';
    const title = ar ? 'التحقق بخطوتين' : 'Two-factor authentication';
    return (
        <AuthLayout
            title={title}
            heading={title}
            description={
                ar
                    ? 'أدخل الرمز الحالي من تطبيق المصادقة أو أحد رموز الاسترداد.'
                    : 'Enter the current code from your authenticator app or a recovery code.'
            }
        >
            <Form
                method="post"
                action="/two-factor-challenge"
                resetOnError={['code']}
                resetOnSuccess
                className="space-y-5"
            >
                {({ errors, processing }) => (
                    <>
                        <FormField
                            name="code"
                            type="password"
                            dir="ltr"
                            autoComplete="one-time-code"
                            required
                            label={ar ? 'رمز التحقق أو الاسترداد' : 'Authentication or recovery code'}
                            error={errors.code}
                        />
                        <PrimaryButton disabled={processing}>
                            {ar ? 'تحقق وسجّل الدخول' : 'Verify and sign in'}
                        </PrimaryButton>
                    </>
                )}
            </Form>
            <Link href="/login" className="mt-5 inline-block text-sm underline">
                {ar ? 'العودة لتسجيل الدخول' : 'Back to login'}
            </Link>
        </AuthLayout>
    );
}
