import { Form, Head, Link } from '@inertiajs/react';

import FormField from '../components/FormField';
import { ClockIcon, MailIcon, MapPinIcon, PhoneIcon, SendIcon, SparklesIcon } from '../components/Icons';
import StatusBanner from '../components/StatusBanner';
import TextareaField from '../components/TextareaField';
import CtaSection from '../components/public/CtaSection';
import PageHero from '../components/public/PageHero';
import { primaryButton, secondaryButton } from '../components/public/buttons';
import { contactContent } from '../content/contact';
import { useLocale } from '../i18n';
import PublicLayout from '../layouts/PublicLayout';

const contactIcons = [MailIcon, PhoneIcon, MapPinIcon, ClockIcon];

const detailKeys = ['email', 'phone', 'address', 'hours'] as const;

const detailLinks: Record<(typeof detailKeys)[number], { href: string | null; ltr: boolean }> = {
    email: { href: 'mailto:hello@laravel-rust.dev', ltr: true },
    phone: { href: 'tel:+966550000000', ltr: true },
    address: { href: null, ltr: false },
    hours: { href: null, ltr: false },
};

export default function Contact() {
    const locale = useLocale();
    const t = contactContent[locale];

    const details = detailKeys.map((key, index) => ({
        icon: contactIcons[index],
        ...t.details[key],
        ...detailLinks[key],
    }));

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
                >
                    <a href="#contact-form" className={primaryButton}>
                        {t.hero.primaryCta}
                        <SendIcon className="h-4 w-4" />
                    </a>
                    <a href="#faq" className={secondaryButton}>
                        {t.hero.secondaryCta}
                    </a>
                </PageHero>

                <section className="page-container py-10 sm:py-14">
                    <div className="grid gap-8 lg:grid-cols-[1.15fr_0.85fr] lg:gap-10">
                        <div
                            id="contact-form"
                            className="scroll-mt-28 rounded-lg border border-line bg-surface p-6 shadow-panel sm:p-9"
                        >
                            <h2 className="text-xl font-semibold tracking-tight text-ink">{t.form.heading}</h2>
                            <p className="mt-2 text-sm leading-7 text-muted">{t.form.intro}</p>

                            <div className="mt-7">
                                <StatusBanner />

                                <Form
                                    action="/contact"
                                    method="post"
                                    noValidate
                                    resetOnSuccess={['name', 'email', 'subject', 'message']}
                                    className="space-y-5"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <div className="grid gap-5 sm:grid-cols-2">
                                                <FormField
                                                    label={t.form.nameLabel}
                                                    name="name"
                                                    type="text"
                                                    autoComplete="name"
                                                    placeholder={t.form.namePlaceholder}
                                                    error={errors.name}
                                                />
                                                <FormField
                                                    label={t.form.emailLabel}
                                                    name="email"
                                                    type="email"
                                                    autoComplete="email"
                                                    placeholder={t.form.emailPlaceholder}
                                                    dir="ltr"
                                                    className="text-left"
                                                    error={errors.email}
                                                />
                                            </div>

                                            <FormField
                                                label={t.form.subjectLabel}
                                                name="subject"
                                                type="text"
                                                placeholder={t.form.subjectPlaceholder}
                                                error={errors.subject}
                                            />

                                            <TextareaField
                                                label={t.form.messageLabel}
                                                name="message"
                                                rows={5}
                                                placeholder={t.form.messagePlaceholder}
                                                error={errors.message}
                                            />

                                            <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
                                                <p className="text-xs leading-6 text-muted">{t.form.privacy}</p>
                                                <button type="submit" disabled={processing} className={primaryButton}>
                                                    {processing ? t.form.submitting : t.form.submit}
                                                    {!processing && <SendIcon className="h-4 w-4" />}
                                                </button>
                                            </div>
                                        </>
                                    )}
                                </Form>
                            </div>
                        </div>

                        <div className="space-y-4">
                            {details.map((detail) => {
                                const Icon = detail.icon;

                                return (
                                    <div
                                        key={detail.label}
                                        className="flex items-start gap-4 rounded-lg border border-line bg-surface p-5 transition hover:border-ink/25"
                                    >
                                        <span className="flex h-11 w-11 shrink-0 items-center justify-center rounded-sm bg-soft text-ink">
                                            <Icon className="h-5 w-5" />
                                        </span>
                                        <div className="min-w-0">
                                            <p className="text-xs font-medium text-muted">{detail.label}</p>
                                            <p className="mt-1 text-[15px] font-semibold text-ink">
                                                {detail.href ? (
                                                    <a
                                                        href={detail.href}
                                                        className="inline-block transition hover:text-ink"
                                                    >
                                                        <span dir={detail.ltr ? 'ltr' : undefined}>{detail.value}</span>
                                                    </a>
                                                ) : (
                                                    <span dir={detail.ltr ? 'ltr' : undefined}>{detail.value}</span>
                                                )}
                                            </p>
                                            <p className="mt-1 text-xs leading-6 text-muted">{detail.hint}</p>
                                        </div>
                                    </div>
                                );
                            })}

                            <div className="relative overflow-hidden rounded-lg bg-night p-6 text-white">
                                <div className="relative">
                                    <span className="flex h-10 w-10 items-center justify-center rounded-md bg-white/10 text-silver">
                                        <SparklesIcon className="h-4.5 w-4.5" />
                                    </span>
                                    <h3 className="mt-4 text-lg font-semibold">{t.help.title}</h3>
                                    <p className="mt-1.5 text-sm leading-7 text-white/60">{t.help.text}</p>
                                    <div className="mt-4 flex flex-wrap gap-2">
                                        <Link
                                            href="/about"
                                            className="rounded-sm border border-white/15 bg-white/5 px-4 py-2 text-xs font-medium text-white transition hover:bg-white/10"
                                        >
                                            {t.help.about}
                                        </Link>
                                        <Link
                                            href="/register"
                                            className="rounded-sm bg-surface px-4 py-2 text-xs font-medium text-ink transition hover:bg-soft"
                                        >
                                            {t.help.register}
                                        </Link>
                                        <Link
                                            href="/login"
                                            className="rounded-sm border border-white/15 bg-white/5 px-4 py-2 text-xs font-medium text-white transition hover:bg-white/10"
                                        >
                                            {t.help.login}
                                        </Link>
                                    </div>
                                </div>
                            </div>
                        </div>
                    </div>

                    <div id="faq" className="mt-20 scroll-mt-28 sm:mt-24">
                        <div className="grid gap-8 lg:grid-cols-[0.8fr_1.2fr] lg:gap-14">
                            <div>
                                <span className="text-xs font-semibold tracking-normal text-ink">{t.faq.eyebrow}</span>
                                <h2 className="mt-3 text-xl font-semibold tracking-tight text-ink sm:text-2xl">
                                    {t.faq.title}
                                </h2>
                                <p className="mt-4 text-sm leading-7 text-body">{t.faq.description}</p>
                            </div>

                            <div className="space-y-3">
                                {t.faq.items.map((faq) => (
                                    <details
                                        key={faq.question}
                                        className="group rounded-lg border border-line bg-surface p-5 transition open:border-ink/25 open:shadow-panel"
                                    >
                                        <summary className="flex cursor-pointer list-none items-center justify-between gap-4 text-sm font-semibold text-ink [&::-webkit-details-marker]:hidden">
                                            {faq.question}
                                            <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-soft text-base leading-none font-medium text-ink transition group-open:rotate-45">
                                                +
                                            </span>
                                        </summary>
                                        <p className="mt-3 text-sm leading-7 text-muted">{faq.answer}</p>
                                    </details>
                                ))}
                            </div>
                        </div>
                    </div>
                </section>

                <CtaSection />
            </PublicLayout>
        </>
    );
}
