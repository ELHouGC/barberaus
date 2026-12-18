# Community and Sharing — Deferred Product Direction

**Status:** Deferred. This document records the recommended product direction only. It does not authorize implementation or freeze the detailed interaction, privacy, moderation, or media contracts.

## 1. Why this is a separate product area

Barberaus already has persistent barber follow/unfollow relationships. The current Client Home presents an honest empty community-feed state, but publishing, feed delivery, reactions, comments, moderation, and sharing workflows are not implemented.

Community sharing should be treated as a product domain of its own. It should complement barber discovery and the reservation journey, not become a dependency for either.

**Priority decision:** community sharing is a later feature. It is not part of B2, B3, B4, or B5 and has no scheduled implementation milestone yet. The agreed sequence remains B2 work arrangements → B3 service management → B4 availability/schedules → B5 booking workflow. Community work may be reprioritized only after these milestones or by an explicit product decision.

## 2. Recommended product shape

The recommended community experience has three surfaces:

1. **Following feed** — updates and portfolio posts from barbers the client follows.
2. **Explore feed** — public work and haircut inspiration that can introduce clients to barbers they have not followed.
3. **Profile galleries** — curated barber portfolio content and, where a client explicitly chooses to share it, client haircut/experience photos.

The feed must not become the booking system. A post can link to a barber profile or service entry point, but booking state and appointment history remain owned by the reservation domain.

## 3. Content types

Recommended initial content types:

- **Barber portfolio post:** haircut result, style example, work-in-progress, or a business update. The barber controls its visibility and may associate it with relevant specialties.
- **Client-shared haircut/experience post:** a client voluntarily shares a photo or experience. It is not automatically a review, endorsement, or proof of a completed reservation.
- **Verified service review (later):** a distinct reservation-linked record created only when the relevant appointment satisfies the agreed completion rules. Do not treat ordinary posts or comments as verified reviews.

Start with image-led posts. Video, stories, live content, direct messaging, groups, and algorithmic recommendation systems should remain out of the initial community scope.

## 4. Privacy and sharing controls

The following is recommended direction, not a finalized policy:

- A person must explicitly publish content; uploading or saving an image to a private profile must not publish it.
- Provide understandable audience controls (for example public, followers, or private/draft) only where the product can enforce them consistently across feeds, profile galleries, search, and direct links.
- Client photos should not be public by default. The client must understand what is being shared and be able to withdraw it.
- Require appropriate consent before publishing an identifiable person's image. A barber must not assume that a customer's presence in a shop grants permission to publish their image.
- Store the content owner and media ownership relationship explicitly. Deleting a post must not accidentally delete an image still referenced by another valid resource.
- Define retention, account deletion, image deletion, and CDN cleanup behavior before enabling public uploads.

The detailed consent model, audience defaults, and handling of minors or other sensitive content require a separate product/privacy review.

## 5. Social interactions

Potential interaction set, to be finalized later:

- Likes/reactions.
- Comments and replies.
- Existing barber follow/unfollow relationship.
- Saves/bookmarks.
- Reporting and blocking.

Do not ship an interaction just because it is familiar from other social apps. Each interaction needs a clear user value, abuse controls, privacy behavior, and moderation path.

## 6. Safety and moderation

A public user-generated-content surface requires operational controls, not only a report button. The later design must cover:

- Reporting posts, comments, profiles, and abusive behavior.
- Blocking and the effect on feeds, search, comments, and profile visibility.
- Rate limits and spam/abuse prevention.
- Content removal, appeal/review workflow, and moderation audit history.
- Account restrictions and repeated-abuse handling.
- Media rights, consent, and deletion requests.

An initial public launch should be limited to the moderation capacity the platform can actually operate.

## 7. Media and architecture boundaries

- Keep community media separate from client avatars and barber profile images, even if upload infrastructure is shared.
- Reuse secure upload and cleanup primitives only after confirming that their ownership, references, and deletion semantics fit multi-post content.
- Model posts, media attachments, reactions, comments, and moderation records as community-owned data. Do not put feed content into `account_views` or `barber_profiles`.
- Do not use community posts as the source of truth for service availability, appointment status, ratings, or verified reviews.
- Consider pagination/cursor stability, feed ranking explainability, cache invalidation, and media delivery only when the feed scope is approved.

## 8. Suggested delivery order when this is reactivated

1. Finalize privacy defaults, consent, and moderation operations.
2. Deliver barber portfolio publishing with reliable media ownership and deletion.
3. Add following-feed delivery and profile galleries.
4. Add client sharing with clear privacy and consent controls.
5. Add reactions/comments and notifications only after abuse handling is operational.
6. Add reservation-verified reviews as a separate feature after appointment lifecycle rules are stable.

## 9. Explicitly deferred

Until this workstream is re-prioritized, do not implement a social feed, post publishing, client photo sharing, reactions, comments, bookmarks, community notifications, messaging, stories, or ranking/recommendation algorithms.

The immediate product priority is the reservation journey. See [Reservations and Appointments](reservations-and-booking.md).
