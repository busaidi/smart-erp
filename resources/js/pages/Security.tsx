import PageHeader from '../components/erp/PageHeader';
import { Form, Head, usePage } from '@inertiajs/react';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';
import { cardClass, fieldClass } from '../components/erp/styles';
import { primaryButton } from '../components/public/buttons';

export default function Security({
    enabled,
    secret,
    codes,
}: {
    enabled: boolean;
    secret: string | null;
    codes: string[] | null;
}) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const { errors } = usePage().props;
    const title = t('أمان الحساب', 'Account security');
    const action = enabled ? 'disable' : secret ? 'confirm' : 'start';
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <div className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader backHref="/dashboard" backLabel={t('لوحة التحكم', 'Dashboard')} title={title} />
                {Object.values(errors).map((v, i) => (
                    <p key={i} role="alert" className="text-red-700">
                        {String(v)}
                    </p>
                ))}
                {codes && (
                    <section className={`${cardClass} space-y-4 p-6`}>
                        <h2>
                            {t(
                                'احفظ رموز الاسترداد الآن. يُستخدم كل رمز مرة واحدة ولن تُعرض مجددًا.',
                                'Save these single-use recovery codes now. They will not be shown again.',
                            )}
                        </h2>
                        {codes.map((code) => (
                            <code dir="ltr" className="block break-all" key={code}>
                                {code}
                            </code>
                        ))}
                    </section>
                )}
                <div className="grid gap-5 lg:grid-cols-2">
                    <Form method="post" action="/security" resetOnSuccess className={`${cardClass} space-y-4 p-6`}>
                        <h2 className="text-lg font-semibold">
                            {t('التحقق بخطوتين', 'Two-factor authentication')} ·{' '}
                            {enabled ? t('مفعّل', 'Enabled') : t('غير مفعّل', 'Disabled')}
                        </h2>
                        {secret && (
                            <>
                                <p>
                                    {t(
                                        'أدخل هذا المفتاح يدويًا في تطبيق المصادقة واختر رمزًا زمنيًا، ثم أكّد أول رمز.',
                                        'Enter this setup key in your authenticator app, choose time-based codes and confirm your first code.',
                                    )}
                                </p>
                                <code dir="ltr" className="block break-all">
                                    {secret}
                                </code>
                            </>
                        )}
                        <input type="hidden" name="action" value={action} />
                        <label className="block">
                            {t('كلمة المرور الحالية', 'Current password')}
                            <input
                                name="password"
                                required
                                type="password"
                                autoComplete="current-password"
                                className={fieldClass}
                            />
                        </label>
                        {(enabled || secret) && (
                            <label className="block">
                                {t('رمز التحقق', 'Verification code')}
                                <input
                                    type="password"
                                    name="token"
                                    autoComplete="one-time-code"
                                    required
                                    className={fieldClass}
                                />
                            </label>
                        )}
                        <button className={primaryButton}>
                            {enabled
                                ? t('تعطيل التحقق بخطوتين', 'Disable two-factor authentication')
                                : secret
                                  ? t('تأكيد وتفعيل', 'Confirm and enable')
                                  : t('ربط تطبيق مصادقة', 'Connect authenticator')}
                        </button>
                    </Form>
                    <Form action="/security" method="post" resetOnSuccess className={`${cardClass} space-y-4 p-6`}>
                        <h2 className="text-lg font-semibold">{t('جلسات الأجهزة', 'Device sessions')}</h2>
                        <input type="hidden" name="action" value="sessions" />
                        <label className="block">
                            {t('كلمة المرور الحالية', 'Current password')}
                            <input
                                name="password"
                                required
                                type="password"
                                autoComplete="current-password"
                                className={fieldClass}
                            />
                        </label>
                        <button className={primaryButton}>
                            {t('تسجيل الخروج من الأجهزة الأخرى', 'Sign out other devices')}
                        </button>
                    </Form>
                </div>
            </div>
        </PublicLayout>
    );
}
