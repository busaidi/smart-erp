import type { ReactNode, SelectHTMLAttributes } from 'react';

interface Props extends Omit<SelectHTMLAttributes<HTMLSelectElement>, 'id'> {
    label: string;
    name: string;
    error?: string;
    hint?: ReactNode;
    children: ReactNode;
}

const baseStyles =
    'w-full min-w-0 appearance-none rounded-sm border bg-surface px-3 py-2.5 pe-10 text-sm text-ink outline-none transition focus:ring-2 disabled:cursor-not-allowed disabled:opacity-60';

const normalStyles = 'border-line focus:border-ink focus:ring-ink/10';

const errorStyles = 'border-red-400 focus:border-red-500 focus:ring-red-500/10';

export default function SelectField({ label, name, error, hint, children, className = '', ...props }: Props) {
    const id = `${name}-field`;
    const errorId = `${id}-error`;

    return (
        <div className="space-y-1.5">
            <div className="flex items-center justify-between gap-3">
                <label htmlFor={id} className="text-[13px] font-medium text-ink">
                    {label}
                </label>
                {hint}
            </div>

            <div className="relative">
                <select
                    id={id}
                    name={name}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={error ? errorId : undefined}
                    className={`${baseStyles} ${error ? errorStyles : normalStyles} ${className}`}
                    {...props}
                >
                    {children}
                </select>
                <svg
                    aria-hidden="true"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth={2}
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    className="pointer-events-none absolute end-4 top-1/2 h-4 w-4 -translate-y-1/2 text-muted"
                >
                    <path d="m6 9 6 6 6-6" />
                </svg>
            </div>

            {error && (
                <p id={errorId} role="alert" className="text-xs font-medium text-red-600">
                    {error}
                </p>
            )}
        </div>
    );
}
