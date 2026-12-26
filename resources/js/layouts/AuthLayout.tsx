import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import LanguageSwitcher from '../components/LanguageSwitcher';
import Logo from '../components/Logo';
import StarterCard from '../components/StarterCard';
import StatusBanner from '../components/StatusBanner';
import { useDocumentLocale } from '../i18n';
import type { SharedProps } from '../types';

interface Props {
    title: string;
    heading: string;
    description?: string;
    children: ReactNode;
}

export default function AuthLayout({ title, heading, description, children }: Props) {
    const locale = useDocumentLocale();
    const { name } = usePage<SharedProps>().props;
    return (
        <main className="flex min-h-svh items-center justify-center p-5 sm:p-8">
            <Head title={title} />
            <StarterCard form>
                <div className="mb-7 flex flex-wrap items-center justify-between gap-3">
                    <Logo />
                    <LanguageSwitcher />
                </div>
                <h1 className="text-xl leading-snug font-semibold tracking-tight">{heading}</h1>
                {description && <p className="mt-2 text-sm leading-6 text-muted">{description}</p>}
                <div className="mt-6">
                    <StatusBanner />
                    {children}
                </div>
                <div className="mt-6 flex flex-wrap items-center justify-between gap-3 border-t border-divider pt-4 text-xs text-muted">
                    <bdi dir="ltr">{name}</bdi>
                    <Link className="underline underline-offset-4 hover:text-ink" href="/">
                        {locale === 'ar' ? 'العودة للرئيسية' : 'Back to home'}
                    </Link>
                </div>
            </StarterCard>
        </main>
    );
}
