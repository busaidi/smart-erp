import PageHeader from '../components/erp/PageHeader';
import { Form, Head, usePage } from '@inertiajs/react';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';
import { cardClass, fieldClass } from '../components/erp/styles';
import { primaryButton, secondaryButton } from '../components/public/buttons';

export default function Security({
    enabled,
    needs_codes,
    qr,
    secret,
    codes,
}: {
    enabled: boolean;
    needs_codes: boolean;
    qr: string | null;
    secret: string | null;
    codes: string[] | null;
}) {
    const ar = useLocale() === 'ar';
    const t = (a: string, b: string) => (ar ? a : b);
    const { errors } = usePage().props;
    const title = t('أمان الحساب', 'Account security');
    const action = secret ? 'confirm' : !enabled ? 'start' : 'regenerate';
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
                    <Form
                        disableWhileProcessing
                        method="post"
                        action="/security"
                        resetOnSuccess
                        className={`${cardClass} space-y-4 p-6`}
                    >
                        <h2 className="text-lg font-semibold">
                            {t('التحقق بخطوتين', 'Two-factor authentication')} ·{' '}
                            {enabled ? t('مفعّل', 'Enabled') : t('غير مفعّل', 'Disabled')}
                        </h2>
                        {needs_codes && (
                            <p role="alert" className="text-sm leading-6 text-muted">
                                {t(
                                    'لا توجد رموز استرداد صالحة. أدخل كلمة المرور ورمز تطبيق المصادقة لإنشاء رموز جديدة واحفظها في مكان آمن.',
                                    'No recovery codes remain. Enter your password and authenticator code to generate new codes and save them securely.',
                                )}
                            </p>
                        )}
                        {secret && (
                            <>
                                <p>
                                    {t(
                                        'امسح الرمز بتطبيق المصادقة أو أدخل المفتاح يدويًا، ثم أدخل الرمز الجديد.',
                                        'Scan the QR code or enter the key manually in your authenticator app, then enter the new code.',
                                    )}
                                </p>
                                {qr && (
                                    <img
                                        className="mx-auto w-52 max-w-full bg-white p-2"
                                        src={'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(qr)}
                                        alt={t('رمز ربط تطبيق المصادقة', 'Authenticator setup QR code')}
                                    />
                                )}
                                <code dir="ltr" className="block break-all">
                                    {secret}
                                </code>
                            </>
                        )}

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
                                {secret
                                    ? t('رمز التطبيق الجديد', 'New authenticator code')
                                    : t('رمز التحقق أو الاسترداد', 'Authentication or recovery code')}
                                <input
                                    type="password"
                                    name="token"
                                    autoComplete="one-time-code"
                                    required
                                    className={fieldClass}
                                />
                            </label>
                        )}
                        {enabled && !secret && (
                            <p className="text-sm text-muted">
                                {t(
                                    'إنشاء رموز جديدة يلغي كل رموز الاسترداد السابقة.',
                                    'Generating new codes invalidates all previous recovery codes.',
                                )}
                            </p>
                        )}
                        <div className="flex flex-wrap gap-3">
                            <button className={primaryButton} name="action" value={action}>
                                {secret
                                    ? t('تأكيد وتفعيل', 'Confirm and enable')
                                    : enabled
                                      ? t('تجديد رموز الاسترداد', 'Regenerate recovery codes')
                                      : t('ربط تطبيق مصادقة', 'Connect authenticator')}
                            </button>
                            {enabled && !secret && (
                                <button className={secondaryButton} name="action" value="disable">
                                    {t('تعطيل التحقق بخطوتين', 'Disable two-factor authentication')}
                                </button>
                            )}
                            {secret && (
                                <button className={secondaryButton} formNoValidate name="action" value="cancel">
                                    {t('إلغاء الربط الجديد', 'Cancel setup')}
                                </button>
                            )}
                        </div>
                    </Form>
                    <Form
                        disableWhileProcessing
                        action="/security"
                        method="post"
                        resetOnSuccess
                        className={`${cardClass} space-y-4 p-6`}
                    >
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
