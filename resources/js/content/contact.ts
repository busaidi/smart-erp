import type { Locale } from '../types';

const ar = {
    metaTitle: 'اتصل بنا',
    hero: {
        eyebrow: 'اتصل بنا',
        titleBefore: 'يسعدنا أن ',
        titleHighlight: 'نسمع منك',
        description:
            'لديك سؤال، اقتراح، أو ترغب في بدء التعاون؟ فريقنا جاهز للإجابة على جميع استفساراتك ومساعدتك في أقرب وقت ممكن.',
        primaryCta: 'أرسل رسالة الآن',
        secondaryCta: 'الأسئلة الشائعة',
    },
    details: {
        email: {
            label: 'البريد الإلكتروني',
            value: 'hello@laravel-rust.dev',
            hint: 'نرد عليك خلال 24 ساعة عمل',
        },
        phone: {
            label: 'الهاتف',
            value: '+966 55 000 0000',
            hint: 'الأحد – الخميس، خلال ساعات العمل',
        },
        address: {
            label: 'العنوان',
            value: 'الرياض، المملكة العربية السعودية',
            hint: 'طريق الملك فهد، برج الأعمال',
        },
        hours: {
            label: 'ساعات العمل',
            value: 'الأحد – الخميس',
            hint: 'من 9:00 صباحاً حتى 5:00 مساءً',
        },
    },
    form: {
        heading: 'أرسل لنا رسالة',
        intro: 'املأ النموذج أدناه وسيرد عليك أحد أعضاء فريقنا خلال 24 ساعة عمل.',
        nameLabel: 'الاسم الكامل',
        namePlaceholder: 'مثال: أحمد محمد',
        emailLabel: 'البريد الإلكتروني',
        emailPlaceholder: 'name@example.com',
        subjectLabel: 'الموضوع',
        subjectPlaceholder: 'كيف يمكننا مساعدتك؟',
        messageLabel: 'الرسالة',
        messagePlaceholder: 'اكتب تفاصيل استفسارك هنا...',
        privacy: 'بإرسالك للرسالة أنت توافق على أن نتواصل معك عبر البريد الإلكتروني.',
        submit: 'إرسال الرسالة',
        submitting: 'جارٍ الإرسال…',
    },
    help: {
        title: 'هل تبحث عن إجابة سريعة؟',
        text: 'تصفّح صفحاتنا أو أنشئ حسابك خلال دقيقة واحدة.',
        about: 'من نحن',
        register: 'إنشاء حساب',
        login: 'تسجيل الدخول',
    },
    faq: {
        eyebrow: 'الأسئلة الشائعة',
        title: 'لديك سؤال؟ ربما تجد إجابته هنا',
        description: 'جمعنا لك إجابات لأكثر الأسئلة شيوعاً. وإن لم تجد ما تبحث عنه، لا تتردد في مراسلتنا.',
        items: [
            {
                question: 'كم يستغرق الرد على الرسالة؟',
                answer: 'نحرص على الرد خلال 24 ساعة عمل، وقد يكون الرد أسرع في أيام الأسبوع.',
            },
            {
                question: 'هل يمكنني تجربة المنصة قبل الاشتراك؟',
                answer: 'نعم، يمكنك إنشاء حساب مجاني والاستفادة من المزايا الأساسية دون أي التزام.',
            },
            {
                question: 'هل بياناتي آمنة؟',
                answer: 'بالتأكيد، نستخدم تشفيراً كاملاً للبيانات وجلسات مصادقة آمنة لحماية حسابك.',
            },
        ],
    },
};

const en: typeof ar = {
    metaTitle: 'Contact Us',
    hero: {
        eyebrow: 'Contact us',
        titleBefore: "We'd love to ",
        titleHighlight: 'hear from you',
        description:
            'Have a question, a suggestion, or want to start working together? Our team is ready to answer all your inquiries and help you as soon as possible.',
        primaryCta: 'Send a message now',
        secondaryCta: 'Read the FAQ',
    },
    details: {
        email: {
            label: 'Email',
            value: 'hello@laravel-rust.dev',
            hint: 'We reply within 24 business hours',
        },
        phone: {
            label: 'Phone',
            value: '+966 55 000 0000',
            hint: 'Sunday – Thursday, during business hours',
        },
        address: {
            label: 'Address',
            value: 'Riyadh, Saudi Arabia',
            hint: 'King Fahd Road, Business Tower',
        },
        hours: {
            label: 'Working hours',
            value: 'Sunday – Thursday',
            hint: '9:00 AM – 5:00 PM',
        },
    },
    form: {
        heading: 'Send us a message',
        intro: 'Fill out the form below and a member of our team will get back to you within 24 business hours.',
        nameLabel: 'Full name',
        namePlaceholder: 'e.g. Ahmed Mohammed',
        emailLabel: 'Email address',
        emailPlaceholder: 'name@example.com',
        subjectLabel: 'Subject',
        subjectPlaceholder: 'How can we help you?',
        messageLabel: 'Message',
        messagePlaceholder: 'Write the details of your inquiry here...',
        privacy: 'By sending this message, you agree that we may contact you by email.',
        submit: 'Send message',
        submitting: 'Sending…',
    },
    help: {
        title: 'Looking for a quick answer?',
        text: 'Browse our pages or create your account in under a minute.',
        about: 'About us',
        register: 'Create account',
        login: 'Log in',
    },
    faq: {
        eyebrow: 'Frequently asked questions',
        title: 'Have a question? You might find the answer here',
        description:
            "We've collected answers to the most common questions. If you can't find what you're looking for, don't hesitate to contact us.",
        items: [
            {
                question: 'How long does it take to get a reply?',
                answer: 'We aim to reply within 24 business hours, and often sooner on weekdays.',
            },
            {
                question: 'Can I try the platform before subscribing?',
                answer: 'Yes, you can create a free account and use the core features with no commitment.',
            },
            {
                question: 'Is my data secure?',
                answer: 'Absolutely. We use full data encryption and secure authentication sessions to protect your account.',
            },
        ],
    },
};

export const contactContent: Record<Locale, typeof ar> = { ar, en };
