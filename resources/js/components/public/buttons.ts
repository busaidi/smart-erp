const base =
    'inline-flex min-h-9 items-center justify-center gap-2 rounded-sm border px-4 py-2 text-sm leading-5 font-medium transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-offset-2';

export const primaryButton = `${base} border-ink bg-ink text-paper hover:bg-strong focus-visible:ring-ink/50 focus-visible:ring-offset-canvas`;

export const secondaryButton = `${base} border-line bg-surface text-ink hover:border-ink hover:bg-soft focus-visible:ring-ink/30 focus-visible:ring-offset-canvas`;

export const onDarkButton = `${base} border-white bg-white text-night hover:bg-silver focus-visible:ring-white/60 focus-visible:ring-offset-night`;

export const onDarkGhostButton = `${base} border border-white/20 bg-white/5 text-white  hover:border-white/50 hover:bg-white/10 focus-visible:ring-white/50 focus-visible:ring-offset-night`;
