import type { InputHTMLAttributes, ReactNode } from 'react';

interface Props extends Omit<InputHTMLAttributes<HTMLInputElement>, 'id'> {
    label: string;
    name: string;
    error?: string;
    hint?: ReactNode;
}

const baseStyles =
    'w-full min-w-0 rounded-sm border bg-surface px-3 py-2.5 text-sm text-ink outline-none transition placeholder:text-muted focus:ring-2 read-only:bg-soft read-only:text-muted disabled:cursor-not-allowed disabled:opacity-60';

const normalStyles = 'border-line focus:border-ink focus:ring-ink/10';

const errorStyles = 'border-red-400 focus:border-red-500 focus:ring-red-500/10';

export default function FormField({ label, name, error, hint, className = '', ...props }: Props) {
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

            <input
                id={id}
                name={name}
                aria-invalid={error ? true : undefined}
                aria-describedby={error ? errorId : undefined}
                className={`${baseStyles} ${error ? errorStyles : normalStyles} ${className}`}
                {...props}
            />

            {error && (
                <p id={errorId} role="alert" className="text-xs font-medium text-red-600">
                    {error}
                </p>
            )}
        </div>
    );
}
