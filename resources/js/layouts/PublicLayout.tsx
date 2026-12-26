import AccountMenu from '../components/AccountMenu';
import { Link, usePage } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import ForwardArrow from '../components/ForwardArrow';
import { CloseIcon, MailIcon, MapPinIcon, MenuIcon, PhoneIcon } from '../components/Icons';
import LanguageSwitcher from '../components/LanguageSwitcher';
import Logo from '../components/Logo';
import { useDocumentLocale } from '../i18n';
import type { SharedProps } from '../types';

const copy = {
    ar: {
        nav: [
            { href: '/', label: 'الرئيسية' },
            { href: '/about', label: 'من نحن' },
            { href: '/contact', label: 'اتصل بنا' },
        ],
        mainNavLabel: 'التنقل الرئيسي',
        mobileNavLabel: 'التنقل للجوال',
        openMenu: 'فتح القائمة',
        closeMenu: 'إغلاق القائمة',
        greeting: 'مرحباً،',
        dashboard: 'لوحة التحكم',
        login: 'تسجيل الدخول',
        startFree: 'ابدأ مجاناً',
        footerDescription:
            'منصة عربية متكاملة تجمع لك أدوات إدارة الأعمال والفرق في مكان واحد، بتصميم أنيق وأداء موثوق.',
        systemStatus: 'جميع الأنظمة تعمل بشكل طبيعي',
        quickLinks: 'روابط سريعة',
        account: 'الحساب',
        register: 'إنشاء حساب جديد',
        forgotPassword: 'استعادة كلمة المرور',
        contact: 'تواصل معنا',
        address: 'الرياض، المملكة العربية السعودية',
        rights: 'جميع الحقوق محفوظة.',
        madeWith: 'صُنع بشغف للمبدعين العرب',
    },
    en: {
        nav: [
            { href: '/', label: 'Home' },
            { href: '/about', label: 'About Us' },
            { href: '/contact', label: 'Contact Us' },
        ],
        mainNavLabel: 'Main navigation',
        mobileNavLabel: 'Mobile navigation',
        openMenu: 'Open menu',
        closeMenu: 'Close menu',
        greeting: 'Welcome,',
        dashboard: 'Dashboard',
        login: 'Log in',
        startFree: 'Start free',
        footerDescription:
            'An all-in-one platform that brings your business and team tools together in one place — with an elegant design and reliable performance.',
        systemStatus: 'All systems operational',
        quickLinks: 'Quick links',
        account: 'Account',
        register: 'Create new account',
        forgotPassword: 'Reset password',
        contact: 'Contact us',
        address: 'Riyadh, Saudi Arabia',
        rights: 'All rights reserved.',
        madeWith: 'Made with passion for creators',
    },
};

interface Props {
    children: ReactNode;
    workspace?: boolean;
}

export default function PublicLayout({ children, workspace = false }: Props) {
    const [open, setOpen] = useState(false);
    const locale = useDocumentLocale();
    const t = copy[locale];
    const page = usePage<SharedProps>();
    const user = page.props.auth.user;
    const path = page.url.split(/[?#]/)[0];

    const isActive = (href: string) => (href === '/' ? path === '/' : path.startsWith(href));

    return (
        <div className="flex min-h-screen flex-col bg-canvas text-ink">
            <header className="sticky top-0 z-50 border-b border-divider bg-canvas print:hidden">
                <div className="page-container flex h-16 items-center gap-2 sm:gap-4">
                    <Logo />

                    <nav className="mx-auto hidden items-center gap-1 lg:flex" aria-label={t.mainNavLabel}>
                        {t.nav.map((item) => {
                            const active = isActive(item.href);

                            return (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    aria-current={active ? 'page' : undefined}
                                    className={`rounded-sm px-4 py-2 text-sm font-medium transition ${
                                        active
                                            ? 'text-ink underline underline-offset-4'
                                            : 'text-body hover:bg-soft hover:text-ink'
                                    }`}
                                >
                                    {item.label}
                                </Link>
                            );
                        })}
                    </nav>

                    <div className="ms-auto hidden items-center gap-2 lg:flex">
                        <LanguageSwitcher />

                        {user ? (
                            <Link
                                href="/dashboard"
                                className="px-3 py-2 text-sm text-body underline-offset-4 hover:text-ink hover:underline"
                            >
                                {t.dashboard}
                            </Link>
                        ) : (
                            <>
                                <Link
                                    href="/login"
                                    className="rounded-sm px-4 py-2 text-sm font-medium text-body transition hover:bg-soft hover:text-ink"
                                >
                                    {t.login}
                                </Link>
                                <Link
                                    href="/register"
                                    className="inline-flex items-center gap-2 rounded-sm bg-ink px-5 py-2 text-sm font-medium text-paper transition hover:bg-strong"
                                >
                                    {t.startFree}
                                    <ForwardArrow className="h-4 w-4" />
                                </Link>
                            </>
                        )}
                    </div>

                    {user && (
                        <div className="ms-auto min-w-0 lg:ms-0">
                            <AccountMenu user={user} onOpen={() => setOpen(false)} />
                        </div>
                    )}
                    <button
                        type="button"
                        onClick={() => setOpen((value) => !value)}
                        aria-expanded={open}
                        aria-controls="mobile-nav"
                        aria-label={open ? t.closeMenu : t.openMenu}
                        className={`${user ? '' : 'ms-auto'} inline-flex size-10 shrink-0 items-center justify-center rounded-sm border border-line bg-surface text-ink transition hover:border-ink lg:hidden`}
                    >
                        {open ? <CloseIcon className="h-5 w-5" /> : <MenuIcon className="h-5 w-5" />}
                    </button>
                </div>

                {open && (
                    <div
                        id="mobile-nav"
                        className="max-h-[calc(100dvh-4rem)] overflow-y-auto border-t border-line bg-canvas px-5 py-4 lg:hidden"
                    >
                        <nav className="flex flex-col gap-1" aria-label={t.mobileNavLabel}>
                            {t.nav.map((item) => {
                                const active = isActive(item.href);

                                return (
                                    <Link
                                        key={item.href}
                                        href={item.href}
                                        onClick={() => setOpen(false)}
                                        aria-current={active ? 'page' : undefined}
                                        className={`rounded-md px-4 py-3 text-sm font-medium transition ${
                                            active ? 'bg-ink text-paper' : 'text-body hover:bg-soft'
                                        }`}
                                    >
                                        {item.label}
                                    </Link>
                                );
                            })}
                        </nav>

                        <div className="mt-3 flex flex-col gap-2 border-t border-line pt-4">
                            {user ? (
                                <>
                                    <Link
                                        href="/dashboard"
                                        onClick={() => setOpen(false)}
                                        className="inline-flex items-center justify-center gap-2 rounded-sm bg-ink px-4 py-3 text-sm font-medium text-paper"
                                    >
                                        {t.dashboard}
                                    </Link>
                                </>
                            ) : (
                                <>
                                    <Link
                                        href="/login"
                                        onClick={() => setOpen(false)}
                                        className="inline-flex items-center justify-center rounded-sm border border-line bg-surface px-4 py-3 text-sm font-medium text-ink"
                                    >
                                        {t.login}
                                    </Link>
                                    <Link
                                        href="/register"
                                        onClick={() => setOpen(false)}
                                        className="inline-flex items-center justify-center gap-2 rounded-sm bg-ink px-4 py-3 text-sm font-medium text-paper"
                                    >
                                        {t.startFree}
                                        <ForwardArrow className="h-4 w-4" />
                                    </Link>
                                </>
                            )}
                        </div>

                        <div className="mt-4 border-t border-line pt-4">
                            <LanguageSwitcher fullWidth />
                        </div>
                    </div>
                )}
            </header>

            <main className={workspace ? 'workspace flex-1' : 'flex-1'}>{children}</main>
            {workspace ? (
                <footer className="border-t border-divider text-[13px] text-muted print:hidden">
                    <div className="page-container flex flex-wrap items-center justify-between gap-3 py-5">
                        <bdi dir="ltr">{page.props.name}</bdi>
                        <Link href="/contact" className="underline underline-offset-4 hover:text-ink">
                            {t.contact}
                        </Link>
                    </div>
                </footer>
            ) : (
                <footer className="bg-night text-white/65 print:hidden">
                    <div className="page-container grid gap-10 py-14 lg:grid-cols-[1.4fr_1fr_1fr_1.2fr]">
                        <div>
                            <Logo tone="light" />
                            <p className="mt-5 max-w-sm text-sm leading-7 text-white/55">{t.footerDescription}</p>
                            <div className="mt-6 flex items-center gap-2 text-xs font-semibold text-white/45">
                                <span className="h-2 w-2 rounded-full bg-emerald-400" />
                                {t.systemStatus}
                            </div>
                        </div>

                        <div>
                            <h3 className="text-sm font-medium text-white">{t.quickLinks}</h3>
                            <ul className="mt-4 space-y-3 text-sm">
                                {t.nav.map((item) => (
                                    <li key={item.href}>
                                        <Link href={item.href} className="transition hover:text-white">
                                            {item.label}
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                        </div>

                        <div>
                            <h3 className="text-sm font-medium text-white">{t.account}</h3>
                            <ul className="mt-4 space-y-3 text-sm">
                                {user ? (
                                    <li>
                                        <Link href="/dashboard" className="transition hover:text-white">
                                            {t.dashboard}
                                        </Link>
                                    </li>
                                ) : (
                                    <>
                                        <li>
                                            <Link href="/login" className="transition hover:text-white">
                                                {t.login}
                                            </Link>
                                        </li>
                                        <li>
                                            <Link href="/register" className="transition hover:text-white">
                                                {t.register}
                                            </Link>
                                        </li>
                                    </>
                                )}
                                <li>
                                    <Link href="/forgot-password" className="transition hover:text-white">
                                        {t.forgotPassword}
                                    </Link>
                                </li>
                            </ul>
                        </div>

                        <div>
                            <h3 className="text-sm font-medium text-white">{t.contact}</h3>
                            <ul className="mt-4 space-y-3 text-sm">
                                <li>
                                    <a
                                        href="mailto:hello@laravel-rust.dev"
                                        className="inline-flex items-center gap-2 transition hover:text-white"
                                    >
                                        <MailIcon className="h-4 w-4 shrink-0" />
                                        <span dir="ltr">hello@laravel-rust.dev</span>
                                    </a>
                                </li>
                                <li>
                                    <a
                                        href="tel:+966550000000"
                                        className="inline-flex items-center gap-2 transition hover:text-white"
                                    >
                                        <PhoneIcon className="h-4 w-4 shrink-0" />
                                        <span dir="ltr">+966 55 000 0000</span>
                                    </a>
                                </li>
                                <li className="inline-flex items-center gap-2">
                                    <MapPinIcon className="h-4 w-4 shrink-0" />
                                    {t.address}
                                </li>
                            </ul>
                        </div>
                    </div>

                    <div className="border-t border-white/10">
                        <div className="page-container flex flex-col items-center justify-between gap-3 py-5 text-xs text-white/40 sm:flex-row">
                            <p>
                                <bdi dir="ltr">© 2026 {page.props.name}.</bdi> {t.rights}
                            </p>
                            <p>{t.madeWith}</p>
                        </div>
                    </div>
                </footer>
            )}
        </div>
    );
}
