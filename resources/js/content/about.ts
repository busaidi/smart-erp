import type { Locale } from '../types';

const ar = {
    metaTitle: 'من نحن',
    hero: {
        eyebrow: 'من نحن',
        titleBefore: 'نصنع أدوات رقمية ',
        titleHighlight: 'يفتخر بها المبدعون العرب',
        description:
            'قصة بدأت بحلم بسيط في الرياض، وأصبحت اليوم شريك نجاح لآلاف الفرق والمنشآت التي تثق بنا لتنمية أعمالها.',
    },
    story: {
        eyebrow: 'قصتنا',
        title: 'بدأنا بفكرة، وأصبحنا شريك نجاح لآلاف الفرق',
        paragraphs: [
            'في عام 2018، انطلقنا من مكتب صغير في الرياض بفكرة بسيطة: لماذا تفتقر الأدوات الرقمية إلى حلول عربية مصممة بعناية لاحتياجات السوق؟ ومنذ ذلك اليوم، ونحن نطوّر منصة تجمع بين القوة والبساطة، وتضع المستخدم العربي في مركز كل قرار.',
            'اليوم، تخدم {appName} آلاف الفرق والمنشآت في ست دول، ونواصل النمو بشغف وثبات — لنصنع أدوات يفخر بها كل مبدع عربي.',
        ],
        points: ['فريق عربي يفهم احتياجات السوق', 'تقنيات حديثة وأداء موثوق', 'شراكة طويلة الأمد مع عملائنا'],
        stats: [
            { value: '+12,000', label: 'عميل يثق بنا' },
            { value: '+40', label: 'عضو في الفريق' },
            { value: '6', label: 'دول حول العالم' },
        ],
        badge: 'منذ 2018',
        yearsValue: '+8',
        yearsUnit: 'سنوات',
        yearsText: 'من الابتكار والشراكة مع عملائنا في العالم العربي',
        projectsValue: '+120',
        projectsLabel: 'مشروع ناجح',
        satisfactionValue: '98%',
        satisfactionLabel: 'رضا العملاء',
    },
    pillars: {
        eyebrow: 'ما يحركنا',
        title: 'رسالتنا ورؤيتنا ونهجنا',
        description: 'ثلاثة مبادئ تحدد ملامح كل ما نبنيه، وتوجه علاقتنا بعملائنا وشركائنا.',
        items: [
            {
                title: 'رسالتنا',
                description:
                    'تمكين المنشآت والفرق العربية من أدوات رقمية عالمية المستوى، بواجهة عربية أنيقة وتجربة بسيطة وسعر عادل.',
            },
            {
                title: 'رؤيتنا',
                description:
                    'أن نكون المنصة الأولى التي يعتمد عليها المبدعون وأصحاب الأعمال في العالم العربي لنموّهم الرقمي.',
            },
            {
                title: 'نهجنا',
                description: 'نبني شراكات طويلة الأمد مع عملائنا، ونستمع لهم ونطوّر باستمرار لنسبق توقعاتهم.',
            },
        ],
    },
    values: {
        eyebrow: 'قيمنا',
        title: 'المبادئ التي تقود قراراتنا',
        description: 'نلتزم بقيم واضحة في كل ما نبنيه وكل تعامل لنا مع عملائنا وفريقنا.',
        items: [
            {
                title: 'الجودة بلا تنازلات',
                description: 'نهتم بأدق التفاصيل لنقدّم تجربة متقنة وموثوقة في كل مرة.',
            },
            {
                title: 'الشفافية والثقة',
                description: 'وضوح كامل في تعاملاتنا وأسعارنا، وبياناتك تبقى ملكك دائماً.',
            },
            {
                title: 'الابتكار المستمر',
                description: 'نستكشف أحدث التقنيات ونوظفها لخدمة أهدافك بأبسط طريقة ممكنة.',
            },
            {
                title: 'العميل في القلب',
                description: 'نجاحك هو مقياس نجاحنا، وفريقنا يرافقك في كل خطوة.',
            },
        ],
    },
    stats: [
        { value: '+12,000', label: 'عميل سعيد حول العالم' },
        { value: '+40', label: 'عضو في فريقنا' },
        { value: '6', label: 'دول نخدمها' },
        { value: '98%', label: 'نسبة رضا العملاء' },
    ],
    team: {
        eyebrow: 'فريقنا',
        title: 'عقول شغوفة تصنع الفرق',
        description: 'نخبة من المطورين والمصممين وخبراء الأعمال، يجمعهم هدف واحد: صناعة أفضل تجربة رقمية عربية.',
        members: [
            {
                initial: 'أ',
                name: 'أحمد الحربي',
                role: 'المؤسس والرئيس التنفيذي',
                bio: 'يقود الرؤية والاستراتيجية بشغف منذ اليوم الأول.',
            },
            {
                initial: 'ل',
                name: 'ليان السالم',
                role: 'مديرة التصميم',
                bio: 'تهتم بأدق التفاصيل لتجربة استخدام عربية استثنائية.',
            },
            {
                initial: 'م',
                name: 'ماجد الدوسري',
                role: 'رئيس الهندسة',
                bio: 'يبني أنظمة سريعة وآمنة وقابلة للتوسع.',
            },
            {
                initial: 'د',
                name: 'دانة العنزي',
                role: 'مديرة نجاح العملاء',
                bio: 'ترافق عملاءنا في كل خطوة لضمان أفضل تجربة.',
            },
        ],
    },
};

const en: typeof ar = {
    metaTitle: 'About Us',
    hero: {
        eyebrow: 'About us',
        titleBefore: 'We craft digital tools ',
        titleHighlight: 'that Arab creators are proud of',
        description:
            'A story that began with a simple dream in Riyadh, and became a success partner for thousands of teams and organizations that trust us to grow their business.',
    },
    story: {
        eyebrow: 'Our story',
        title: 'It started with an idea, and became a success partner for thousands of teams',
        paragraphs: [
            "In 2018, we started from a small office in Riyadh with a simple question: why do digital tools lack solutions carefully designed for the needs of the region? Since that day, we've been building a platform that combines power and simplicity, and puts the user at the center of every decision.",
            'Today, {appName} serves thousands of teams and organizations across six countries, and we keep growing with passion and determination — to build tools that every creator is proud of.',
        ],
        points: [
            'An Arab team that understands market needs',
            'Modern technology and reliable performance',
            'A long-term partnership with our clients',
        ],
        stats: [
            { value: '+12,000', label: 'Clients who trust us' },
            { value: '+40', label: 'Team members' },
            { value: '6', label: 'Countries worldwide' },
        ],
        badge: 'Since 2018',
        yearsValue: '+8',
        yearsUnit: 'years',
        yearsText: 'of innovation and partnership with our clients across the Arab world',
        projectsValue: '+120',
        projectsLabel: 'Successful projects',
        satisfactionValue: '98%',
        satisfactionLabel: 'Client satisfaction',
    },
    pillars: {
        eyebrow: 'What drives us',
        title: 'Our mission, vision, and approach',
        description:
            'Three principles that shape everything we build and guide our relationships with clients and partners.',
        items: [
            {
                title: 'Our mission',
                description:
                    'Empowering Arab organizations and teams with world-class digital tools, through an elegant interface, a simple experience, and fair pricing.',
            },
            {
                title: 'Our vision',
                description:
                    'To be the first platform that creators and business owners across the Arab world rely on for their digital growth.',
            },
            {
                title: 'Our approach',
                description:
                    'We build long-term partnerships with our clients, listen to them, and continuously improve to exceed their expectations.',
            },
        ],
    },
    values: {
        eyebrow: 'Our values',
        title: 'The principles that guide our decisions',
        description:
            'We are committed to clear values in everything we build and every interaction with our clients and our team.',
        items: [
            {
                title: 'Quality without compromise',
                description:
                    'We care about the smallest details to deliver a polished, reliable experience every time.',
            },
            {
                title: 'Transparency and trust',
                description: 'Complete clarity in our dealings and pricing, and your data always remains yours.',
            },
            {
                title: 'Continuous innovation',
                description:
                    'We explore the latest technologies and apply them to serve your goals in the simplest way possible.',
            },
            {
                title: 'Clients at the heart',
                description:
                    'Your success is our measure of success, and our team stands by you every step of the way.',
            },
        ],
    },
    stats: [
        { value: '+12,000', label: 'Happy clients around the world' },
        { value: '+40', label: 'Members of our team' },
        { value: '6', label: 'Countries we serve' },
        { value: '98%', label: 'Client satisfaction rate' },
    ],
    team: {
        eyebrow: 'Our team',
        title: 'Passionate minds making the difference',
        description:
            'A select group of developers, designers, and business experts, united by one goal: creating the best digital experience.',
        members: [
            {
                initial: 'A',
                name: 'Ahmed Al-Harbi',
                role: 'Founder & CEO',
                bio: 'Has led the vision and strategy with passion since day one.',
            },
            {
                initial: 'L',
                name: 'Layan Al-Salem',
                role: 'Head of Design',
                bio: 'Obsesses over the details to deliver an exceptional user experience.',
            },
            {
                initial: 'M',
                name: 'Majed Al-Dosari',
                role: 'Head of Engineering',
                bio: 'Builds fast, secure, and scalable systems.',
            },
            {
                initial: 'D',
                name: 'Danah Al-Anazi',
                role: 'Client Success Manager',
                bio: 'Supports our clients at every step to ensure the best experience.',
            },
        ],
    },
};

export const aboutContent: Record<Locale, typeof ar> = { ar, en };
