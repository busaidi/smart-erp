import { Head, usePage } from '@inertiajs/react';

import {
    AwardIcon,
    CheckIcon,
    EyeIcon,
    HeartIcon,
    ShieldIcon,
    SparklesIcon,
    TargetIcon,
    UsersIcon,
} from '../components/Icons';
import CtaSection from '../components/public/CtaSection';
import PageHero from '../components/public/PageHero';
import { aboutContent } from '../content/about';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';
import type { SharedProps } from '../types';

const pillarIcons = [TargetIcon, EyeIcon, UsersIcon];

const valueIcons = [AwardIcon, ShieldIcon, SparklesIcon, HeartIcon];

const memberGradients = ['from-ink to-silver', 'from-night to-silver', 'from-night to-silver', 'from-night to-silver'];

export default function About() {
    const locale = useLocale();
    const t = aboutContent[locale];
    const { name } = usePage<SharedProps>().props;

    return (
        <>
            <Head title={t.metaTitle} />

            <PublicLayout>
                <PageHero
                    eyebrow={t.hero.eyebrow}
                    title={
                        <>
                            {t.hero.titleBefore}
                            <span className="text-muted">{t.hero.titleHighlight}</span>
                        </>
                    }
                    description={t.hero.description}
                />

                <section className="page-container py-10 sm:py-14">
                    <div className="grid items-center gap-14 lg:grid-cols-2 lg:gap-16">
                        <div>
                            <span className="text-xs font-semibold tracking-normal text-ink">{t.story.eyebrow}</span>
                            <h2 className="mt-3 text-xl font-semibold tracking-tight text-ink sm:text-2xl">
                                {t.story.title}
                            </h2>

                            {t.story.paragraphs.map((paragraph, index) => (
                                <p
                                    key={index}
                                    className={`${index === 0 ? 'mt-5' : 'mt-4'} text-sm leading-7 text-body`}
                                >
                                    {paragraph.replace('{appName}', () => name)}
                                </p>
                            ))}

                            <ul className="mt-7 space-y-3">
                                {t.story.points.map((point) => (
                                    <li key={point} className="flex items-center gap-3 text-sm font-medium text-ink">
                                        <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-soft text-body">
                                            <CheckIcon className="h-3.5 w-3.5" />
                                        </span>
                                        {point}
                                    </li>
                                ))}
                            </ul>

                            <div className="mt-9 grid grid-cols-3 gap-4">
                                {t.story.stats.map((stat) => (
                                    <div key={stat.label}>
                                        <p className="text-xl font-semibold tracking-tight text-ink sm:text-3xl">
                                            {stat.value}
                                        </p>
                                        <p className="mt-1 text-xs font-medium text-muted">{stat.label}</p>
                                    </div>
                                ))}
                            </div>
                        </div>

                        <div className="grid grid-cols-2 gap-4">
                            <div className="relative col-span-2 overflow-hidden rounded-lg bg-night p-7 text-white shadow-panel">
                                <div className="relative">
                                    <span className="inline-flex items-center gap-2 rounded-sm border border-white/15 bg-white/5 px-3.5 py-1.5 text-xs font-medium text-silver">
                                        <SparklesIcon className="h-3.5 w-3.5" />
                                        {t.story.badge}
                                    </span>
                                    <p className="mt-4 text-5xl font-semibold tracking-tight">
                                        {t.story.yearsValue}{' '}
                                        <span className="text-xl font-medium">{t.story.yearsUnit}</span>
                                    </p>
                                    <p className="mt-2 text-sm leading-7 text-silver">{t.story.yearsText}</p>
                                </div>
                            </div>

                            <div className="rounded-lg border border-line bg-surface p-5">
                                <span className="flex h-10 w-10 items-center justify-center rounded-sm bg-soft text-ink">
                                    <TargetIcon className="h-5 w-5" />
                                </span>
                                <p className="mt-4 text-3xl font-semibold tracking-tight text-ink">
                                    {t.story.projectsValue}
                                </p>
                                <p className="mt-1 text-xs font-medium text-muted">{t.story.projectsLabel}</p>
                            </div>

                            <div className="rounded-lg border border-line bg-soft p-5">
                                <span className="flex h-10 w-10 items-center justify-center rounded-md bg-surface text-ink">
                                    <HeartIcon className="h-5 w-5" />
                                </span>
                                <p className="mt-4 text-3xl font-semibold tracking-tight text-ink">
                                    {t.story.satisfactionValue}
                                </p>
                                <p className="mt-1 text-xs font-medium text-muted">{t.story.satisfactionLabel}</p>
                            </div>
                        </div>
                    </div>
                </section>

                <section className="border-y border-line bg-surface/60">
                    <div className="page-container py-10 sm:py-14">
                        <div className="mx-auto max-w-2xl text-center">
                            <span className="text-xs font-semibold tracking-normal text-ink">{t.pillars.eyebrow}</span>
                            <h2 className="mt-3 text-xl font-semibold tracking-tight text-ink sm:text-2xl">
                                {t.pillars.title}
                            </h2>
                            <p className="mt-4 text-sm leading-7 text-body">{t.pillars.description}</p>
                        </div>

                        <div className="mt-7 grid overflow-hidden rounded-lg border border-line bg-divider gap-px md:grid-cols-3">
                            {t.pillars.items.map(({ title, description }, index) => {
                                const Icon = pillarIcons[index];

                                return (
                                    <article key={title} className="bg-surface p-6">
                                        <span className="flex h-12 w-12 items-center justify-center rounded-sm bg-soft text-ink">
                                            <Icon className="h-5 w-5" />
                                        </span>
                                        <h3 className="mt-5 text-base font-semibold text-ink">{title}</h3>
                                        <p className="mt-2 text-sm leading-7 text-muted">{description}</p>
                                    </article>
                                );
                            })}
                        </div>
                    </div>
                </section>

                <section className="page-container py-10 sm:py-14">
                    <div className="mx-auto max-w-2xl text-center">
                        <span className="text-xs font-semibold tracking-normal text-ink">{t.values.eyebrow}</span>
                        <h2 className="mt-3 text-xl font-semibold tracking-tight text-ink sm:text-2xl">
                            {t.values.title}
                        </h2>
                        <p className="mt-4 text-sm leading-7 text-body">{t.values.description}</p>
                    </div>

                    <div className="mt-7 grid overflow-hidden rounded-lg border border-line bg-divider gap-px sm:grid-cols-2 lg:grid-cols-4">
                        {t.values.items.map(({ title, description }, index) => {
                            const Icon = valueIcons[index];

                            return (
                                <article key={title} className="bg-surface p-6">
                                    <div className="flex items-center justify-between">
                                        <span className="flex h-11 w-11 items-center justify-center rounded-sm bg-soft text-ink">
                                            <Icon className="h-5 w-5" />
                                        </span>
                                        <span className="text-xs font-medium text-muted">0{index + 1}</span>
                                    </div>
                                    <h3 className="mt-5 text-base font-semibold text-ink">{title}</h3>
                                    <p className="mt-2 text-sm leading-7 text-muted">{description}</p>
                                </article>
                            );
                        })}
                    </div>
                </section>

                <section className="page-container">
                    <div className="relative overflow-hidden rounded-lg bg-night px-6 py-12 sm:px-12 sm:py-14">
                        <div className="relative grid grid-cols-2 gap-8 lg:grid-cols-4">
                            {t.stats.map((stat) => (
                                <div key={stat.label} className="text-center">
                                    <p className="text-3xl font-semibold tracking-tight text-white sm:text-4xl">
                                        {stat.value}
                                    </p>
                                    <p className="mt-2 text-xs font-semibold text-silver sm:text-sm">{stat.label}</p>
                                </div>
                            ))}
                        </div>
                    </div>
                </section>

                <section className="page-container py-10 sm:py-14">
                    <div className="mx-auto max-w-2xl text-center">
                        <span className="text-xs font-semibold tracking-normal text-ink">{t.team.eyebrow}</span>
                        <h2 className="mt-3 text-xl font-semibold tracking-tight text-ink sm:text-2xl">
                            {t.team.title}
                        </h2>
                        <p className="mt-4 text-sm leading-7 text-body">{t.team.description}</p>
                    </div>

                    <div className="mt-7 grid overflow-hidden rounded-lg border border-line bg-divider gap-px sm:grid-cols-2 lg:grid-cols-4">
                        {t.team.members.map((member, index) => (
                            <article key={member.name} className="overflow-hidden bg-surface">
                                <div
                                    className={`relative flex h-36 items-center justify-center bg-linear-to-br ${memberGradients[index]}`}
                                >
                                    <div
                                        aria-hidden="true"
                                        className="absolute inset-0 opacity-20 [background-image:radial-gradient(circle_at_20%_20%,white_1.5px,transparent_1.5px)] [background-size:18px_18px]"
                                    />
                                    <span className="relative flex h-20 w-20 items-center justify-center rounded-sm border-4 border-white/30 bg-white/20 text-2xl font-semibold text-white backdrop-blur-sm">
                                        {member.initial}
                                    </span>
                                </div>

                                <div className="p-5">
                                    <h3 className="text-base font-semibold text-ink">{member.name}</h3>
                                    <p className="mt-1 text-xs font-medium text-ink">{member.role}</p>
                                    <p className="mt-3 text-sm leading-7 text-muted">{member.bio}</p>
                                </div>
                            </article>
                        ))}
                    </div>
                </section>

                <CtaSection />
            </PublicLayout>
        </>
    );
}
