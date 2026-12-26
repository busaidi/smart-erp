import type { ButtonHTMLAttributes } from 'react';

export default function PrimaryButton({
    className = '',
    type = 'submit',
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement>) {
    return (
        <button
            type={type}
            className={`inline-flex w-full min-w-0 items-center justify-center gap-2 rounded-sm bg-ink px-3 py-2.5 text-sm font-medium text-paper transition hover:bg-strong focus:outline-none focus-visible:ring-2 focus-visible:ring-ink/40 focus-visible:ring-offset-2 focus-visible:ring-offset-canvas disabled:cursor-not-allowed disabled:opacity-60 ${className}`}
            {...props}
        />
    );
}
