import { Form, Link } from '@inertiajs/react';
import { useEffect, useId, useRef, useState } from 'react';
import { useLocale } from '../i18n';
import type { User } from '../types';
import { UsersIcon, ShieldIcon, FileChartIcon, LogOutIcon, LayoutGridIcon } from './Icons';

export function Avatar({ name }: { name: string }) {
    return (
        <span
            aria-hidden="true"
            className="inline-grid size-8 shrink-0 place-items-center rounded-full bg-ink text-sm font-medium text-paper"
        >
            {Array.from(name.trim())[0]?.toUpperCase()}
        </span>
    );
}

export default function AccountMenu({ user, onOpen }: { user: User; onOpen: () => void }) {
    const ar = useLocale() === 'ar';
    const [open, setOpen] = useState(false);
    const root = useRef<HTMLDivElement>(null);
    const trigger = useRef<HTMLButtonElement>(null);
    const id = useId();

    useEffect(() => {
        if (!open) return;
        function dismiss(event: Event) {
            if (event.target instanceof Node && !root.current?.contains(event.target)) setOpen(false);
        }
        document.addEventListener('pointerdown', dismiss);
        document.addEventListener('focusin', dismiss);
        return () => {
            document.removeEventListener('pointerdown', dismiss);
            document.removeEventListener('focusin', dismiss);
        };
    }, [open]);

    const links = [
        { href: '/profile', label: ar ? 'ملفي الشخصي' : 'My profile', icon: UsersIcon },
        { href: '/dashboard', label: ar ? 'لوحة التحكم' : 'Dashboard', icon: LayoutGridIcon },
        { href: '/security', label: ar ? 'أمان الحساب' : 'Account security', icon: ShieldIcon },
        { href: '/payslips', label: ar ? 'قسائم راتبي' : 'My payslips', icon: FileChartIcon },
    ];
    const item =
        'flex w-full items-center gap-3 rounded-sm px-3 py-2.5 text-start text-sm text-body transition-colors hover:bg-soft hover:text-ink focus-visible:bg-soft';
    return (
        <div
            ref={root}
            className="relative min-w-0"
            onKeyDown={(event) => {
                if (event.key === 'Escape' && open) {
                    setOpen(false);
                    trigger.current?.focus();
                }
            }}
        >
            <button
                ref={trigger}
                type="button"
                aria-expanded={open}
                aria-controls={open ? id : undefined}
                className="flex min-h-10 max-w-full items-center gap-1.5 rounded-md p-1 text-sm font-medium hover:bg-soft aria-expanded:bg-soft sm:gap-2"
                onClick={() => {
                    if (!open) onOpen();
                    setOpen(!open);
                }}
            >
                <Avatar name={user.name} />
                <bdi className="max-w-20 truncate sm:max-w-32">{user.name}</bdi>
                <svg
                    viewBox="0 0 16 16"
                    aria-hidden="true"
                    className={`size-3.5 shrink-0 motion-safe:transition-transform ${open ? 'rotate-180' : ''}`}
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                >
                    <path d="m3 6 5 5 5-5" />
                </svg>
            </button>
            {open && (
                <div
                    id={id}
                    className="absolute -end-10 top-full z-50 mt-2 max-h-[calc(100dvh-5rem)] w-64 max-w-[calc(100vw-2.5rem)] overflow-y-auto rounded-lg border border-line bg-surface p-1.5 shadow-panel lg:end-0"
                >
                    <div className="mb-1 border-b border-divider px-3 py-3 wrap-anywhere">
                        <p className="text-sm font-semibold">
                            <bdi>{user.name}</bdi>
                        </p>
                        <bdi dir="ltr" className="text-xs text-muted">
                            {user.email}
                        </bdi>
                    </div>
                    {!user.disabled &&
                        links.map(({ href, label, icon: Icon }) => (
                            <Link key={href} href={href} onClick={() => setOpen(false)} className={item}>
                                <Icon className="size-4" aria-hidden="true" />
                                {label}
                            </Link>
                        ))}
                    <Form method="post" action="/logout" className="mt-1 border-t border-divider pt-1">
                        {({ processing }) => (
                            <button type="submit" className={item} disabled={processing}>
                                <LogOutIcon className="size-4" aria-hidden="true" />
                                {ar ? 'تسجيل الخروج' : 'Log out'}
                            </button>
                        )}
                    </Form>
                </div>
            )}
        </div>
    );
}
