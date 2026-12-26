import { Head, Link, usePage } from '@inertiajs/react';
import { useState } from 'react';
import ForwardArrow from '../components/ForwardArrow';
import {
    ShoppingCartIcon,
    TruckIcon,
    PackageIcon,
    CalculatorIcon,
    FileChartIcon,
    UsersIcon,
} from '../components/Icons';
import StarterCard from '../components/StarterCard';
import QuickLinks from '../components/public/QuickLinks';
import { primaryButton, secondaryButton } from '../components/public/buttons';
import { landingContent } from '../content/landing';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';
import type { SharedProps } from '../types';

const icons = [ShoppingCartIcon, TruckIcon, PackageIcon, CalculatorIcon, FileChartIcon, UsersIcon];
const balances = [30, 22, 34];

export default function Landing() {
    const locale = useLocale();
    const t = landingContent[locale];
    const { auth } = usePage<SharedProps>().props;
    const [stage, setStage] = useState(0);
    const balance = balances[stage];
    return (
        <PublicLayout>
            <Head title={t.title}>
                <meta name="description" content={t.intro} />
            </Head>
            <div className="page-container">
                <section className="flex justify-center py-7 sm:py-10">
                    <StarterCard>
                        <p className="mb-5 text-[13px] font-medium text-muted">{t.eyebrow}</p>
                        <h1 className="text-[26px] leading-snug font-semibold tracking-tight">
                            {t.heading} <span className="block text-muted">{t.emphasis}</span>
                        </h1>
                        <p className="mt-3 max-w-md text-sm leading-6 text-body">{t.intro}</p>
                        <QuickLinks
                            links={[
                                <a key="features" href="#features">
                                    {t.explore}
                                </a>,
                                <a key="example" href="#example">
                                    {t.example}
                                </a>,
                            ]}
                        />
                        <Link href={auth.user ? '/dashboard' : '/register'} className={primaryButton}>
                            {auth.user ? t.dashboard : t.register}
                        </Link>
                    </StarterCard>
                </section>
                <section id="features" className="scroll-mt-24 py-6">
                    <h2 className="mb-5 text-xl font-semibold">{t.modules}</h2>
                    <div className="grid gap-px overflow-hidden rounded-lg border border-line bg-line sm:grid-cols-2 lg:grid-cols-3">
                        {t.features.map(([title, description], i) => {
                            const Icon = icons[i];
                            return (
                                <article key={title} className="bg-surface p-6">
                                    <Icon aria-hidden="true" className="mb-4 size-5 text-body" />
                                    <h3 className="text-base font-semibold">{title}</h3>
                                    <p className="mt-2 text-sm leading-7 text-muted">{description}</p>
                                </article>
                            );
                        })}
                    </div>
                </section>
                <section
                    id="example"
                    className="my-10 grid scroll-mt-24 items-stretch overflow-hidden rounded-lg border border-line bg-surface shadow-panel md:grid-cols-2"
                >
                    <div className="p-6 sm:p-10">
                        <p className="mb-3 text-[13px] text-muted">{t.example}</p>
                        <h2 className="text-xl leading-relaxed font-semibold">{t.question}</h2>
                        <p className="mt-3 max-w-sm text-sm leading-6 text-body">{t.explanation}</p>
                        <div className="mt-6 flex flex-wrap gap-2">
                            {t.stages.map((label, i) => (
                                <button
                                    type="button"
                                    key={label}
                                    aria-pressed={stage === i}
                                    onClick={() => setStage(i)}
                                    className="rounded-sm border border-line px-3 py-2 text-[13px] hover:border-ink aria-pressed:border-ink aria-pressed:bg-ink aria-pressed:text-paper"
                                >
                                    {label}
                                </button>
                            ))}
                        </div>
                    </div>
                    <div className="flex flex-col justify-center bg-night p-6 text-white sm:p-10">
                        <p className="text-sm text-silver">{t.stock}</p>
                        <output aria-live="polite" className="my-5 flex items-baseline gap-2">
                            <strong className="text-5xl font-medium tabular-nums">
                                {balance.toLocaleString(locale === 'ar' ? 'ar-EG' : 'en')}
                            </strong>
                            {t.units}
                        </output>
                        <div aria-hidden="true" className="grid grid-cols-10 gap-1.5">
                            {Array.from({ length: 40 }, (_, i) => (
                                <span
                                    key={i}
                                    className={`h-3 rounded-xs motion-safe:transition-colors ${i < balance ? 'bg-white' : 'bg-white/15'}`}
                                />
                            ))}
                        </div>
                    </div>
                </section>
                <section className="flex flex-wrap items-center justify-between gap-5 py-6 pb-16">
                    <h2 className="text-xl font-semibold">{t.contact}</h2>
                    <Link href="/contact" className={secondaryButton}>
                        {t.talk}
                        <ForwardArrow className="size-4" />
                    </Link>
                </section>
            </div>
        </PublicLayout>
    );
}
