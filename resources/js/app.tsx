import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

void createInertiaApp({
    serverHead: true,
    title: (title, page) => {
        const name = page.props.name;
        if (typeof name !== 'string' || !name || title === name) return title;
        return title ? `${title} · ${name}` : name;
    },
    progress: {
        color: '#706f6c',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
