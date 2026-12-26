import { Form, Head, Link, usePage } from '@inertiajs/react';
import { Avatar } from '../components/AccountMenu';
import FormField from '../components/FormField';
import LanguageSwitcher from '../components/LanguageSwitcher';
import StatusBanner from '../components/StatusBanner';
import PageHeader from '../components/erp/PageHeader';
import { cardClass } from '../components/erp/styles';
import { primaryButton } from '../components/public/buttons';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';
import type { SharedProps } from '../types';

export default function Profile({ roles }: { roles: string[] }) {
    const {
        auth: { user },
    } = usePage<SharedProps>().props;
    const ar = useLocale() === 'ar';
    const t = (a: string, e: string) => (ar ? a : e);
    const title = t('ملفي الشخصي', 'My profile');
    if (!user) return null;
    return (
        <PublicLayout workspace>
            <Head title={title} />
            <section className="page-container space-y-6 py-7 sm:py-10">
                <PageHeader backHref="/dashboard" backLabel={t('لوحة التحكم', 'Dashboard')} title={title} />
                <StatusBanner />
                <div className={`${cardClass} grid overflow-hidden lg:grid-cols-[2fr_3fr]`}>
                    <div className="min-w-0 divide-y divide-divider border-b border-divider bg-canvas lg:border-e lg:border-b-0">
                        <div className="flex items-center gap-3 p-5 sm:p-7">
                            <Avatar name={user.name} />
                            <div className="min-w-0 wrap-anywhere">
                                <h2 className="font-semibold">
                                    <bdi>{user.name}</bdi>
                                </h2>
                                <bdi dir="ltr" className="text-muted">
                                    {user.email}
                                </bdi>
                            </div>
                        </div>
                        <dl className="grid gap-5 p-5 grid-cols-2 sm:p-7 lg:grid-cols-1 xl:grid-cols-2">
                            <div>
                                <dt className="mb-1 text-muted">{t('الأدوار', 'Roles')}</dt>
                                <dd className="wrap-anywhere">
                                    {roles.length
                                        ? roles
                                              .map((role) =>
                                                  role === 'admin' ? t('مدير النظام', 'Administrator') : role,
                                              )
                                              .join(ar ? '، ' : ', ')
                                        : t('بانتظار التعيين', 'Pending assignment')}
                                </dd>
                            </div>
                            <div>
                                <dt className="mb-1 text-muted">{t('حالة البريد الإلكتروني', 'Email status')}</dt>
                                <dd>
                                    {user.email_verified_at ? t('تم التحقق', 'Verified') : t('غير مؤكد', 'Unverified')}
                                </dd>
                            </div>
                        </dl>
                    </div>
                    <div className="min-w-0 divide-y divide-divider">
                        <Form method="put" action="/profile" className="p-5 sm:p-7">
                            {({ processing, errors }) => (
                                <div className="grid items-start gap-4 sm:grid-cols-[1fr_auto]">
                                    <FormField
                                        key={user.name}
                                        name="name"
                                        label={t('الاسم المعروض', 'Display name')}
                                        defaultValue={user.name}
                                        autoComplete="name"
                                        maxLength={100}
                                        required
                                        error={errors.name}
                                    />
                                    <button className={`${primaryButton} sm:mt-7`} disabled={processing}>
                                        {t('حفظ التغييرات', 'Save changes')}
                                    </button>
                                </div>
                            )}
                        </Form>
                        <div className="flex flex-wrap items-center justify-between gap-3 p-5 sm:px-7">
                            <span>{t('لغة الواجهة', 'Interface language')}</span>
                            <LanguageSwitcher />
                        </div>
                        <div className="flex flex-wrap gap-5 p-5 sm:px-7 [&>a]:underline">
                            <Link href="/security">{t('أمان الحساب', 'Account security')}</Link>
                            <Link href="/payslips">{t('قسائم راتبي', 'My payslips')}</Link>
                        </div>
                    </div>
                </div>
            </section>
        </PublicLayout>
    );
}
