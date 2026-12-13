# PDR-0001 — Client-first accounts and immediate barber profile publication

- **Status:** Confirmed
- **Date:** 2026-12-13
- **Decision owner:** Product owner

## Context

A person who works as a barber may also use Barberaus as a client. Making people choose one mutually exclusive account type during registration would create an unnecessary distinction and make the account harder to evolve.

The early product also needs a low-friction way for barbers to create a public profile and portfolio. Legal and identity confirmation are important future trust capabilities, but they are not prerequisites for the initial portfolio-publication experience.

## Decision

### 1. Every account starts as a client

- Registration and email verification do not ask the user to choose between a client account and a barber account.
- Once verified, every account starts with the client experience and client capabilities.
- A client can later start barber onboarding from **Account Settings** using a **Become a Barber** entry point.
- Becoming a barber adds a barber profile/capability to the existing account. It does not create a second login or replace the client's existing capabilities.
- A barber remains able to use Barberaus as a client. Client and barber are complementary capabilities, not mutually exclusive account types.

### 2. Early barber profiles and portfolios publish immediately

- In the early product, when a barber completes their profile and submits it for publication, the public profile and portfolio become visible immediately.
- There is no manual pre-publication review or legal/identity confirmation gate in this initial publication policy.
- Publication must not be represented as proof that the person's identity, legal status, qualifications, or professional credentials have been verified by Barberaus. The product must not imply a verification badge or equivalent assurance that has not actually been earned.

### 3. Legal and identity confirmation come later

- Once the product is more mature, Barberaus will establish appropriate legal and identity confirmation workflows.
- The design of those workflows is deliberately deferred. Their evidence requirements, provider/process, data handling, review and appeal procedures, user-facing status, and effect on profile visibility or permissions require a separate product and security decision.
- This decision does not pre-approve any particular verification method or require that future verification must automatically hide an already-published profile.

## Alternatives considered

| Alternative | Decision |
|---|---|
| Ask users to select client or barber during initial registration | Rejected. It forces an unnecessary early choice and treats the capabilities as mutually exclusive. |
| Require a separate barber account/login | Rejected. A barber can also be a client, so both capabilities belong to the same account. |
| Hold every early barber portfolio for manual review before publication | Rejected for the initial product. The chosen early policy is immediate publication after the barber submits a completed profile. |
| Require legal and identity confirmation before early publication | Deferred. These workflows will be established when the product is more mature. |

## Consequences and boundaries

- The initial signup and client onboarding journey remains client-first; this decision does not add a client/barber choice to registration.
- Barber onboarding is a later, account-settings entry point and must preserve the existing client experience.
- The account identity and barber-profile identity must be modelled so that adding a barber profile does not create a second user account.
- Immediate publication reduces onboarding friction but means a public profile is not a platform-verified identity or professional credential. Product copy must not blur that distinction.
- This record confirms product direction; it is not a complete barber-onboarding specification and does not authorize implementing every future barber/shop capability.
- Required profile fields, work arrangements, location and shop relationships, services and pricing, availability, portfolio media rules, profile editing, moderation/abuse handling, and account/profile claiming still need their own specifications before implementation.

## References

- [Primary user journeys](../user-journeys.md)
- [V1 client onboarding specification](../specs/v1-client-onboarding.md)
- [Future product features](../specs/future-features.md)

