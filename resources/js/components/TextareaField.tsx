import type { ReactNode, TextareaHTMLAttributes } from 'react';

interface Props extends Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, 'id'> {
    label: string;
    name: string;
    error?: string;
    hint?: ReactNode;
}

const baseStyles =
    'w-full min-w-0 resize-y rounded-sm border bg-surface px-3 py-2.5 text-sm leading-7 text-ink outline-none transition placeholder:text-muted focus:ring-2 disabled:cursor-not-allowed disabled:opacity-60';

const normalStyles = 'border-line focus:border-ink focus:ring-ink/10';

const errorStyles = 'border-red-400 focus:border-red-500 focus:ring-red-500/10';

export default function TextareaField({ label, name, error, hint, className = '', rows = 5, ...props }: Props) {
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

            <textarea
                id={id}
                name={name}
                rows={rows}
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
