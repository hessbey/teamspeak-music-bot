## Summary

<!-- What does this change and why? Link the related issue, e.g. "Closes #12". -->

## How was it tested?

<!-- Commands run, manual checks in TeamSpeak or on the dashboard, end-to-end scenario. -->

## Checklist

- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass
- [ ] Dashboard changes: `npm run typecheck`, `npm run lint`, `npm test` and `npm run build` pass in `dashboard/`
- [ ] Texts shown to users (chat replies, dashboard) exist in English and French (`tr!` in Rust, `messages.ts` catalogues in the dashboard); code, comments and logs are in English
- [ ] Documentation updated if documented behaviour changed (`docs/`, and README.md and README.fr.md if they cover it)
- [ ] CHANGELOG.md updated under "Unreleased" for user-visible changes
