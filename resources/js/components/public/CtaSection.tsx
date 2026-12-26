import { Link } from '@inertiajs/react';

import { useLocale } from '../../i18n';
import ForwardArrow from '../ForwardArrow';
import { primaryButton, secondaryButton } from './buttons';

const copy = {
    ar: {
        badge: 'انطلق اليوم',
        title: 'جاهز تبدأ رحلتك معنا؟',
        description: 'أنشئ حسابك مجاناً خلال دقيقة واحدة، واكتشف كيف يمكن لمنصتنا أن تختصر عليك الوقت وتضاعف إنتاجيتك.',
        primary: 'أنشئ حسابك مجاناً',
        secondary: 'تحدّث إلى فريقنا',
    },
    en: {
        badge: 'Get started today',
        title: 'Ready to start your journey with us?',
        description:
            'Create your free account in under a minute and discover how our platform saves you time and boosts your productivity.',
        primary: 'Create your free account',
        secondary: 'Talk to our team',
    },
};

export default function CtaSection() {
    const locale = useLocale();
    const t = copy[locale];

    return (
        <section className="page-container pb-12">
            <div className="flex flex-wrap items-center justify-between gap-6 border-t border-line pt-8">
                <div className="max-w-xl">
                    <p className="text-xs font-medium text-muted">{t.badge}</p>
                    <h2 className="mt-2 text-xl font-semibold">{t.title}</h2>
                    <p className="mt-2 text-sm leading-6 text-body">{t.description}</p>
                </div>
                <div className="flex flex-wrap gap-2">
                    <Link href="/register" className={primaryButton}>
                        {t.primary}
                    </Link>
                    <Link href="/contact" className={secondaryButton}>
                        {t.secondary}
                        <ForwardArrow className="size-4" />
                    </Link>
                </div>
            </div>
        </section>
    );
}
