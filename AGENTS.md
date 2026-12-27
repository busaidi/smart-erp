# Laravel for Rust Application

This is a full-stack Laravel for Rust application with an Inertia + React + TypeScript + Tailwind frontend.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — Database migrations.
- `resources/js/pages/` — Inertia React page components.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Use this repository as the workspace root in Codex Cloud and locally. Read the linked `SKILL.md` for each relevant area, even if the skill is absent from the session's skill list. Run commands from the repository root and resolve Markdown links relative to their file.

Keep project skills and their supporting files under `.agents/skills/`. Link new skills here and run `python3 -B -X utf8 .agents/skills/erp-docs-and-plans/scripts/check_docs.py` to verify the index.

- [erp-ui-design](.agents/skills/erp-ui-design/SKILL.md) — Apply the Smart ERP theme whenever creating, editing or reviewing a page, form or UI component. Match the dashboard width and margins using the shared page container.
- [erp-operating-policies](.agents/skills/erp-operating-policies/SKILL.md) — When valid business workflows differ by customer, make the choice configurable per company. Preserve existing defaults, enforce constraints on the server and protect approved history. See the [architecture decision](docs/architecture/operating-policies.md).
- [erp-docs-and-plans](.agents/skills/erp-docs-and-plans/SKILL.md) — Maintain the [project documentation](docs/README.md) and verification evidence. Use the [unified ERP roadmap](docs/plans/ERP_ROADMAP.md) for all module tasks and `docs/architecture/` for durable decisions.
- [writing-laravel-rust-apps](.agents/skills/writing-laravel-rust-apps/SKILL.md) — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- [database-and-models](.agents/skills/database-and-models/SKILL.md) — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- [validation-and-input](.agents/skills/validation-and-input/SKILL.md) — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- [auth-and-authorization](.agents/skills/auth-and-authorization/SKILL.md) — Session/request authentication, two-factor authentication, personal access tokens, password confirmation, auth pages, `#[policy]` structs, and permission checks.
- [queues-and-workflows](.agents/skills/queues-and-workflows/SKILL.md) — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- [ai-sdk](.agents/skills/ai-sdk/SKILL.md) — AI agents, tools, structured output, streaming chat, conversations, embeddings, media generation, classification, and AI fakes.
- [testing-laravel-rust-apps](.agents/skills/testing-laravel-rust-apps/SKILL.md) — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- [inertia-frontend](.agents/skills/inertia-frontend/SKILL.md) — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- [upgrading-laravel-rust](.agents/skills/upgrading-laravel-rust/SKILL.md) — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
