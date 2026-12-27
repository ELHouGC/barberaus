# Arabic Localization and RTL — Branch Roadmap

**Status:** In progress; locale foundation and initial Arabic dictionaries are committed.  
**Branch:** `feat/arabic-rtl-localization`  
**Base:** `main` at `36293f3816f6978f50876e3d90fe53a7d0905443`  
**Product:** Barberaus existing client application and current barber-profile/onboarding screens.  
**Planning target:** Six focused engineering hours for a demonstrable first implementation. This is a timebox, not a guarantee of exhaustive RTL hardening.

## Objective

Add Arabic as a first-class application locale and implement right-to-left behavior across the existing application without disturbing English or French behavior.

The goal is a real, testable Arabic user journey—not translated labels placed on an otherwise left-to-right interface.

This branch is independent of the active B2 shop-domain branch and must not change or merge B2 work.

## Current source baseline

The existing client already uses Vue I18n and has English and French locale namespaces:

- `client/src/i18n/index.ts` registers `en` and `fr`.
- `client/src/i18n/locales/en/` and `fr/` contain `auth`, `client`, `errors`, `onboarding`, and `validation` dictionaries.
- The French schema is typed against the English message schema.
- Locale initialization reads a saved `locale` value from local storage and otherwise detects the browser language.
At the start of this branch, Arabic, a user-facing runtime switcher, and global RTL direction management were missing. Those foundations are now implemented; the remaining sections below record the work still awaiting verification.

Arabic is now registered in the client locale registry. Locale selection is available in authentication screens, the client application header, barber onboarding and the barber workspace. Explicit selections are persisted, browser locale tags such as `ar-DZ` are normalized, and the document `lang`/`dir` attributes stay synchronized with the active locale. The initial Arabic dictionaries are typed against the English message schema.

A new forward-only migration, server/migrations/20261228090000_arabic_localization.sql, now adds Arabic values and requires non-empty en, fr and ar values for the required JSONB catalogs. It preserves nullable optional tag labels. The migration has been committed but has not yet been applied to a local database.

The database-backed catalogs expose localized JSONB fields:

- `haircut_style_photos.alt_text`
- `haircut_style_collections.display_name`
- `haircut_style_tags.display_name`
- `barber_specialties.display_name`

The catalog/API contract should remain locale-neutral: the client selects the display value for the active locale. Stable keys and persisted user preferences must not be translated or changed.

## Implementation progress

- [x] Add Arabic dictionaries for the existing five message namespaces, with matching keys and interpolation placeholders.
- [x] Register Arabic and normalize saved/browser locale tags.
- [x] Add runtime language selection to the current authentication, client and barber surfaces.
- [x] Persist explicit selection and synchronize document `lang` and `dir`.
- [x] Add Arabic values for haircut collections, photo alt text, style tags and barber specialties, with a forward-only migration and updated JSONB constraints.
- [x] Complete a first-pass RTL audit across the in-scope auth, onboarding, client discovery/profile and barber screens, including logical CSS positioning and mixed-script inputs/content.
- [ ] Run the client production build and focused device/screen verification.

**Verification so far:** all five locale namespaces (auth, client, errors, onboarding and validation) parse and have matching nested keys and interpolation placeholders across English, French and Arabic. The active discovery screen now resolves barber specialty names from the localized catalogue, and profile/workspace labels use the active locale.

**Not yet verified:** migration execution against PostgreSQL, npm run build, runtime language switching/persistence, visual layout checks, and Android/iOS device behavior. No build or device test is being reported as passed.

## Scope

### 1. Locale infrastructure and language selection

- Register `ar` alongside `en` and `fr` in the single locale registry.
- Add the Arabic message schema, typed against the English schema so missing keys are caught by TypeScript.
- Implement a visible language selector in an appropriate existing application surface; do not create a separate settings subsystem.
- Apply locale changes immediately without restarting the application.
- Persist an explicitly selected locale and restore it on startup.
- Retain browser-language detection as the initial default when no saved preference exists.
- Synchronize the document's `lang` and `dir` attributes whenever the locale changes:
  - `en` and `fr`: `ltr`
  - `ar`: `rtl`
- Keep English as the existing fallback locale.

### 2. Arabic message dictionaries

Add Arabic translations for all existing namespaces:

- `auth.json`
- `client.json`
- `errors.json`
- `onboarding.json`
- `validation.json`

Cover the current authentication and recovery screens, client onboarding, haircut preferences, discovery, client profile/feed, barber onboarding, and the current Barber workspace.

Use natural Arabic terminology. The product owner is a native Arabic speaker and will review wording and terminology. Do not silently leave user-facing English strings outside the dictionaries where they are part of the current application experience.

### 3. Dynamic catalog localization

- Audit all current database-backed localized catalog rows and relevant JSONB constraints before writing a migration.
- Add Arabic values for existing active haircut collections, photo descriptions/alt text, translatable tags, and barber specialties.
- Add a new forward-only migration. Do not edit historical migrations.
- Update the relevant constraints so supported localized values are valid while preserving existing English/French data and the nullable behavior of optional tag display names.
- Keep catalog keys, specialty keys, semantic preference tags, API identity and persisted user data language-independent.
- Update client display selection to use the active locale with the existing English fallback.

Do not translate arbitrary user-generated names, addresses, or profile content as part of this task.

### 4. RTL layout and interaction audit

Set direction centrally from the active locale, then audit and correct the existing screens and shared components.

Priority coverage:

- Authentication: login, signup, verification, profile recovery.
- Client onboarding: avatar, style preferences, location/discovery.
- Client experience: navigation, feed, discovery filters/cards, profile.
- Barber experience: become-a-barber flow and current Barber workspace.
- Shared auth/onboarding layouts, form controls, dialogs, cards, avatar tools and action/navigation components.

Implementation rules:

- Prefer CSS logical properties (`margin-inline-start`, `padding-inline-end`, `inset-inline-start`, etc.) over physical left/right assumptions.
- Correct alignment and ordering where the reading direction changes, without blindly reversing every flex row.
- Mirror only directional icons whose meaning changes with direction; do not mirror brand, media, location or other non-directional icons.
- Check labels, validation messages, progress indicators, dialogs, focus order and long Arabic text.
- Keep email addresses, verification codes, dates, URLs, user-entered names, location suggestions and other Latin/numeric tokens legible using local LTR or automatic direction where appropriate.
- Preserve existing responsive behavior and English/French layouts.

### 5. Verification and portfolio evidence

Developer-side verification is separate from the product owner's acceptance review.

Required checks:

- Run `npm run build` from `client/` (includes the existing TypeScript/Vue type-check and production build).
- Verify locale switching in both directions: English/French to Arabic and back.
- Verify the selected locale survives an application restart.
- Verify `document.documentElement.lang` and `dir` for all three locales.
- Walk the core auth, onboarding, discovery, profile and barber screens in Arabic.
- Verify dynamic haircut catalog and barber-specialty labels in Arabic.
- Check mixed Arabic/Latin content and narrow mobile layouts for clipping, overflow or incorrect ordering.
- Run a focused Android emulator/device smoke test if the local environment is available.
- Do not claim iOS device verification unless it is actually performed.
- Record exact commands and outcomes. Do not mark checks as passed without evidence.

After implementation and verification, prepare portfolio evidence from the real running application:
- A short screen recording (target 45–60 seconds) showing language switching and a real Arabic user journey.
- Three or four genuine screenshots showing English/Arabic comparison and RTL details.
- A concise case-study description linking the public repository.

The video and case-study packaging are follow-up presentation work, not part of the six-hour engineering timebox.

## Six-hour implementation timebox

| Phase | Work | Target |
|---|---|---:|
| 1 | Source inventory, locale registry, switcher, persistence and document direction | 45 min |
| 2 | Arabic translations for the existing five namespaces | 90 min |
| 3 | Add Arabic values and constraints for dynamic database catalogs | 45 min |
| 4 | RTL layout and component corrections across existing screens | 120 min |
| 5 | Build, focused smoke/regression checks and corrections | 60 min |
| **Total** | | **360 min / 6 hours** |

The timebox prioritizes a complete, demonstrable core Arabic journey. If the six-hour limit is reached before every edge case is resolved, document the remaining issues and continue with a hardening pass. Do not reduce verification or claim full RTL support merely to meet the timebox.

## Acceptance criteria

The branch is ready for review when:

1. Arabic is registered as a supported locale alongside English and French.
2. The user can switch languages at runtime through an existing application surface.
3. The chosen language persists across application restart.
4. The document's language and direction are correct for each locale.
5. All current user-facing static message namespaces have Arabic translations with no unintended fallback for in-scope screens.
6. Dynamic haircut catalog and barber-specialty content has Arabic display values.
7. The principal auth, onboarding, client and barber journeys are navigable in RTL.
8. English and French behavior remains intact.
9. The client production build succeeds.
10. Verification results and any untested device/platform cases are recorded accurately.

## Explicit non-goals

- No B2 shop, membership, branch, notification, or tenant-context changes.
- No B3 service catalogue, B4 scheduling, or B5 booking work.
- No redesign of Barberaus or unrelated component refactoring.
- No new backend business workflows or changes to identity, event, or preference models.
- No translation of user-generated content.
- No claim of exhaustive production RTL coverage across every device and screen size within six hours.
- No new dependency unless the existing stack cannot satisfy a demonstrated requirement.

## Delivery rules

- Work only on `feat/arabic-rtl-localization`; do not change `main` directly.
- Keep the scope limited to this localization feature.
- Preserve the existing B2 branch and its unmerged PR independently.
- Do not add GitHub Actions by default; local verification is preferred.
- Update this roadmap with actual implementation status, verification evidence, and remaining limitations before handoff.
- Do not merge without the product owner's explicit approval.
