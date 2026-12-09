import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

void createInertiaApp({
    title: (title) => (title ? `${title} — Nesavent UNESA` : 'Nesavent — Tiket & Event Kampus UNESA'),
    serverHead: true,
    progress: {
        color: '#D99B16',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
